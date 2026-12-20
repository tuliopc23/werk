import { t } from '@lingui/core/macro';
import { plainCueText, type SubtitleCue } from '@/lib/subtitles/cues';
import {
  embeddedSubtitles,
  readsOwnSubtitles,
  type EmbeddedSubtitles,
} from '@/lib/subtitles/embedded';
import type { FileSubtitle } from '@/lib/subtitles/file-subtitle';
import { subtitleHeight, subtitleScale } from '@/lib/subtitles/style';
import type { PictureSurface, SubtitleLayer } from '@/lib/subtitles/surface';
import { ownTrackLabel } from '@/lib/playback/controller';
import {
  CONVERTED_AUDIO,
  defaultAudioCodec,
  defaultAudioOrdinal,
  preferredAudio,
} from '@/lib/playback/codecs';
import { firstInLanguages } from '@/lib/languages';
import { audioCodes } from '@/lib/playback/track-picks';
import {
  drawSubtitle,
  EMBEDDED as OWN,
  fetchCues,
  ownLines,
  ownSubtitleTrack,
  ownTrackLost,
  readOwnCues,
} from '@/lib/playback/page-subtitles';
import {
  liveUserAgent,
  type EngineFactory,
  type EngineFile,
  type EngineState,
  type EngineTrack,
  type ServerSubtitle,
  type VideoFrame,
} from '@/lib/playback/engine';
import type { AvPlay } from '.';
import {
  convertTrack,
  ensureAudioService,
  type Conversion,
} from './audio-convert';

interface AvTrack {
  index: number;
  language?: string;
  codec?: string;
  label: string;
}

const AVPLAY = 'embedded:';
const TICK_MS = 250;
// A seek is given this long to call back before the queue moves on.
const SEEK_WATCHDOG_MS = 6000;
/** Samsung's TVs since 2018 can't decode it. */
const DTS = /dts/i;

/**
 * AVPlay's `extra_info` is JSON on most TVs and loose `key:"value"` text on
 * others; a language read neither way is filled from the server's streams.
 */
function parseExtraInfo(raw: string | undefined): Record<string, string> {
  if (!raw) return {};
  try {
    return JSON.parse(raw) ?? {};
  } catch {}
  const info: Record<string, string> = {};
  for (const pair of raw.split(/[;,|]/)) {
    const at = pair.indexOf(':');
    if (at < 0) continue;
    const key = pair.slice(0, at).trim().replace(/^"|"$/g, '');
    const value = pair
      .slice(at + 1)
      .trim()
      .replace(/^"|"$/g, '');
    if (key && value) info[key] = value;
  }
  return info;
}

/** Tags that name no language, so a pick must not match on them. */
const NO_LANGUAGE = new Set(['', 'und', 'unk', 'zxx']);

function tracksOf(av: AvPlay, type: 'AUDIO' | 'TEXT'): AvTrack[] {
  return av
    .getTotalTrackInfo()
    .filter((t) => t.type === type)
    .map((t, i) => {
      const info = parseExtraInfo(t.extra_info);
      const named = info.language ?? info.track_lang;
      const language =
        named && !NO_LANGUAGE.has(named.toLowerCase()) ? named : undefined;
      const codec = info.fourCC;
      return {
        index: t.index,
        language,
        codec,
        label: ownTrackLabel(
          type === 'AUDIO' ? codec : undefined,
          language,
          i + 1
        ),
      };
    });
}

/** The TV's own error code stays in every message, so "Why won't it play" can show it. */
function errorMessage(error: unknown): string {
  const code = String((error as { name?: string } | null)?.name ?? error);
  if (/CONNECTION|NETWORK|INVALID_URI|TIMEOUT/i.test(code))
    return t`the TV could not load the stream (${code})`;
  if (/NOT_SUPPORTED|UNSUPPORTED/i.test(code))
    return t`the TV cannot play this format (${code})`;
  return t`the TV's player failed (${code})`;
}

function videoSizeOf(av: AvPlay): { width: number; height: number } | null {
  try {
    const video = av.getCurrentStreamInfo().find((t) => t.type === 'VIDEO');
    const info = JSON.parse(video?.extra_info ?? '{}') as Record<
      string,
      string
    >;
    const width = Number(info.Width ?? info.width);
    const height = Number(info.Height ?? info.height);
    return width && height ? { width, height } : null;
  } catch {
    return null;
  }
}

/**
 * Samsung's own player, drawn beneath the page through an
 * `application/avplayer` object. Of a file's subtitles it lists and reads only
 * plain text, without languages, and it draws none and can't fetch them. So the
 * page lists the file's own tracks from the file, and draws text from its text,
 * and styled scripts and PGS pictures over the picture. Its volume is the TV's.
 */
/** The engine that opened AVPlay last, which alone may close it. */
let openedBy: object | null = null;

export const avPlayEngine: EngineFactory = (emit) => {
  const self = {};
  const av = window.webapis!.avplay!;
  const audioControl = window.tizen?.tvaudiocontrol;
  const report = (state: EngineState) => emit({ type: 'state', state });
  let file: EngineFile | null = null;
  let subtitles: ServerSubtitle[] = [];
  let position = 0;
  // When AVPlay last said where it was, and whether it was playing on.
  let positionAt = 0;
  let playing = false;
  let videoSize: { width: number; height: number } | null = null;
  let object: HTMLObjectElement | null = null;
  let liftHeight = subtitleHeight();
  let sizeScale = subtitleScale();
  let layer: SubtitleLayer | null = null;
  let assFailed = false;
  let embedded: EmbeddedSubtitles | null = null;
  // The file's own subtitle tracks the page can show, once read.
  let ownTracks: FileSubtitle[] | null = null;
  let audioTracks: AvTrack[] = [];
  let textTracks: AvTrack[] = [];
  let prepared = false;
  let ownCues: SubtitleCue[] = [];
  let stopOwnText = () => {};
  // Tracks whose reads failed for good, which AVPlay draws as text instead.
  const lost = new Set<string>();
  const moved = new Set<() => void>();
  let delayMs = 0;
  let externalCues: SubtitleCue[] = [];
  let embeddedCue: SubtitleCue | null = null;
  let subtitle: string | null = null;
  // No other call may reach AVPlay until a seek reports back.
  let seeking = false;
  let seekingSince = 0;
  let nextSeek: number | null = null;
  let queued: (() => void)[] = [];
  let teardown = () => {};
  // The audio of this file converted on the TV, when its own track can't play.
  let conversion: Conversion | null = null;
  const run = (fn: () => void) => {
    if (seeking) queued.push(fn);
    else fn();
  };
  let frame: VideoFrame | null = null;
  // AVPlay places its picture in a 1920x1080 space, whatever the screen.
  const place = () => {
    const sx = 1920 / innerWidth;
    const sy = 1080 / innerHeight;
    const r = frame ?? { x: 0, y: 0, width: innerWidth, height: innerHeight };
    // AVPlay refuses a rect past the screen's edges.
    const width = Math.min(Math.round(r.width * sx), 1920);
    const height = Math.min(Math.round(r.height * sy), 1080);
    av.setDisplayRect(
      Math.min(Math.max(Math.round(r.x * sx), 0), 1920 - width),
      Math.min(Math.max(Math.round(r.y * sy), 0), 1080 - height),
      width,
      height
    );
  };

  // AVPlay letterboxes its picture in the whole window, under the page.
  const surface: PictureSurface = {
    box() {
      const { innerWidth: w, innerHeight: h } = window;
      if (!videoSize) return { x: 0, y: 0, width: w, height: h };
      const scale = Math.min(w / videoSize.width, h / videoSize.height);
      const width = videoSize.width * scale;
      const height = videoSize.height * scale;
      return { x: (w - width) / 2, y: (h - height) / 2, width, height };
    },
    zIndex: () => 'auto',
    insert: (canvas) =>
      object ? object.after(canvas) : document.body.prepend(canvas),
    frames(shown) {
      let frame = 0;
      let lastMs = 0;
      const tick = () => {
        // Between AVPlay's reports its clock runs on, as it only plays at 1x.
        let ms = playing ? position + performance.now() - positionAt : position;
        // A report a little behind the estimate isn't a step back.
        if (playing && ms < lastMs && lastMs - ms < TICK_MS * 2) ms = lastMs;
        lastMs = ms;
        const { width, height } = videoSize ?? surface.box();
        shown({ mediaTime: ms / 1000, width, height });
        frame = requestAnimationFrame(tick);
      };
      frame = requestAnimationFrame(tick);
      return () => cancelAnimationFrame(frame);
    },
    watch(onMoved) {
      moved.add(onMoved);
      window.addEventListener('resize', onMoved);
      return () => {
        moved.delete(onMoved);
        window.removeEventListener('resize', onMoved);
      };
    },
  };

  const showText = () => {
    const at = position - delayMs;
    // A long film's cues pile up behind the reader; drop those well past.
    if (ownCues.length > 256) {
      let drop = 0;
      while (drop < ownCues.length && ownCues[drop].endMs < at - 10_000) drop++;
      if (drop) ownCues.splice(0, drop);
    }
    const cues = [...externalCues, ...ownCues, embeddedCue].filter(
      (c): c is SubtitleCue => !!c && c.startMs <= at && at < c.endMs
    );
    emit({
      type: 'subtitle-text',
      text: cues.map((c) => plainCueText(c.text)).join('\n'),
    });
  };

  const conversionFailed = () =>
    emit({ type: 'failed', error: t`the TV could not convert this audio` });

  /** AVPlay refuses an audio change while paused, so it plays for the switch. */
  const selectAudio = (index: number) => {
    const wasPaused = !playing;
    try {
      if (wasPaused) av.play();
      av.setSelectTrack('AUDIO', index);
      if (wasPaused) av.pause();
    } catch {
      // Refused in this state; the poll shows which track plays.
    }
    // Read back what actually plays, so the menu shows the truth, not the ask.
    setTimeout(() => {
      if (!file) return;
      try {
        const heard = av
          .getCurrentStreamInfo()
          .find((t) => t.type === 'AUDIO')?.index;
        if (heard !== undefined) report({ audio: String(heard) });
      } catch {}
    }, 1000);
  };

  const seekTo = (ms: number) => {
    position = ms;
    positionAt = performance.now();
    emit({ type: 'position', positionMs: ms });
    if (seeking) {
      nextSeek = ms;
      return;
    }
    seeking = true;
    seekingSince = performance.now();
    let settled = false;
    let watchdog: ReturnType<typeof setTimeout> | undefined;
    const done = () => {
      if (settled) return;
      settled = true;
      clearTimeout(watchdog);
      seeking = false;
      const next = nextSeek;
      nextSeek = null;
      if (next !== null) return seekTo(next);
      const fns = queued;
      queued = [];
      fns.forEach((fn) => fn());
    };
    // Some TVs never call a seek back, which would hold every later call.
    watchdog = setTimeout(done, SEEK_WATCHDOG_MS);
    const seek = () => {
      try {
        av.seekTo(ms, done, done);
      } catch {
        done();
      }
    };
    if (!conversion) return seek();
    // The rewritten file must have the audio at the target before AVPlay seeks.
    conversion.prepare(ms).then(seek, () => {
      done();
      conversionFailed();
    });
  };

  /** AVPlay lists a file's plain text tracks alone, in the file's order. */
  const avPlayTrackOf = (track: FileSubtitle): AvTrack | undefined => {
    const texts = ownTracks?.filter((t) => t.kind === 'text') ?? [];
    const at = texts.indexOf(track);
    return texts.length === textTracks.length ? textTracks[at] : undefined;
  };

  const listTracks = () => {
    const tracks: EngineTrack[] = [
      ...audioTracks.map((t) => ({
        id: String(t.index),
        type: 'audio' as const,
        label: t.label,
        lang: t.language,
        unplayable: DTS.test(t.codec ?? ''),
      })),
      ...(ownTracks?.length
        ? ownTracks.map(ownSubtitleTrack)
        : textTracks.map((t) => ({
            id: `${AVPLAY}${t.index}`,
            type: 'subtitle' as const,
            label: t.label,
            lang: t.language,
          }))),
    ];
    emit({ type: 'tracks', tracks });
  };

  const setSubtitle = (id: string | null) => {
    subtitle = id;
    externalCues = [];
    embeddedCue = null;
    ownCues = [];
    stopOwnText();
    stopOwnText = () => {};
    layer?.destroy();
    layer = null;
    report({ subtitle: id });
    const reading = id && lost.has(id) ? null : embedded;
    const markLost = () => {
      lost.add(id!);
      setSubtitle(id);
    };
    const picked = drawSubtitle(
      id,
      {
        own: ownTracks ?? [],
        embedded: reading,
        server: subtitles,
      },
      surface,
      { delayMs, height: liftHeight, scale: sizeScale },
      {
        assFailed,
        onAssFail() {
          assFailed = true;
          setSubtitle(id);
        },
        onLost: markLost,
      }
    );
    layer = picked.layer;
    const own = picked.own;
    let native = own
      ? avPlayTrackOf(own)
      : textTracks.find((t) => `${AVPLAY}${t.index}` === id);
    if (picked.drawn) native = undefined;
    else if (own && reading && !native)
      stopOwnText = readOwnCues(reading, own.number, ownCues, {
        read: showText,
        lost(error) {
          ownTrackLost(error);
          markLost();
        },
      });
    run(() => {
      try {
        if (native) av.setSelectTrack('TEXT', native.index);
        av.setSilentSubtitle(!native);
      } catch {}
    });
    if (own || native || picked.drawn || !picked.server) return showText();
    fetchCues(picked.server.url, (read) => {
      if (subtitle !== id) return;
      externalCues = read;
      showText();
    });
  };

  return {
    load(next) {
      teardown();
      file = next;
      subtitles = next.subtitles;
      position = next.startMs;
      delayMs = next.subtitleDelayMs;
      subtitle = null;
      externalCues = [];
      embeddedCue = null;
      seeking = false;
      nextSeek = null;
      queued = [];
      report({
        volume: (audioControl?.getVolume() ?? 100) / 100,
        muted: audioControl?.isMute() ?? false,
      });
      positionAt = performance.now();
      playing = false;
      videoSize = null;
      ownTracks = null;
      audioTracks = [];
      textTracks = [];
      prepared = false;
      lost.clear();
      if (readsOwnSubtitles(next.source)) {
        const opened = embeddedSubtitles(
          next.url,
          next.headers,
          undefined,
          next.prefs.SubtitleMode === 'None'
        );
        embedded = opened;
        void opened.subtitles.then((found) => {
          if (embedded !== opened) return;
          ownTracks = found;
          if (!prepared) return;
          listTracks();
          const shown = textTracks.findIndex(
            (t) => `${AVPLAY}${t.index}` === subtitle
          );
          const texts = ownTracks.filter((t) => t.kind === 'text');
          if (shown >= 0 && texts.length === textTracks.length)
            setSubtitle(`${OWN}${texts[shown].number}`);
        });
      }
      const shown = document.createElement('object');
      object = shown;
      shown.type = 'application/avplayer';
      // The video shows through all beneath the object, so it sits under the page's background.
      shown.style.cssText =
        'position:fixed;left:0;top:0;width:100%;height:100%;z-index:-20';
      document.body.prepend(shown);

      let positioned = false;
      const onPrepared = () => {
        videoSize = videoSizeOf(av);
        moved.forEach((onMoved) => onMoved());
        audioTracks = tracksOf(av, 'AUDIO');
        textTracks = tracksOf(av, 'TEXT');
        // AVPlay often names no language; the server's streams line up with
        // its rows by their order among their own kind, so borrow theirs.
        const serverAudio = (next.source.MediaStreams ?? [])
          .filter((s) => s.Type === 'Audio')
          .slice()
          .sort((a, b) => (a.Index ?? 0) - (b.Index ?? 0));
        const serverText = (next.source.MediaStreams ?? [])
          .filter((s) => s.Type === 'Subtitle')
          .slice()
          .sort((a, b) => (a.Index ?? 0) - (b.Index ?? 0));
        audioTracks.forEach((t, i) => {
          const lang = serverAudio[i]?.Language;
          if (!t.language && lang && !NO_LANGUAGE.has(lang.toLowerCase()))
            t.language = lang;
        });
        textTracks.forEach((t, i) => {
          const lang = serverText[i]?.Language;
          if (!t.language && lang && !NO_LANGUAGE.has(lang.toLowerCase()))
            t.language = lang;
        });
        if (__LEGACY_TV__)
          (window as unknown as Record<string, unknown>).__werkLastTracks =
            [
              ...audioTracks.map((t) => `A${t.index} ${t.codec ?? '?'} ${t.language ?? '?'}`),
              ...textTracks.map((t) => `T${t.index} ${t.language ?? '?'}`),
            ].join(' · ') || 'none';
        prepared = true;
        const duration = av.getDuration();
        if (duration) report({ durationMs: duration });
        let current = av
          .getCurrentStreamInfo()
          .find((t) => t.type === 'AUDIO')?.index;
        // Pick the user's audio before the first frame, not after the file's
        // own subtitle list settles seconds later.
        const wanted = firstInLanguages(
          audioCodes(next.prefs, next.source),
          audioTracks,
          (t) => t.language
        );
        if (wanted && wanted.index !== current) {
          try {
            av.setSelectTrack('AUDIO', wanted.index);
            current = wanted.index;
          } catch {}
        }
        report({ audio: current === undefined ? null : String(current) });
        // Loaded now: audio picks must not wait on the subtitle listing.
        listTracks();
        emit({ type: 'loaded' });
        void (embedded?.listed() ?? Promise.resolve()).then(() => {
          if (file !== next) return;
          listTracks();
        });
        // Already there where the seek before preparing took.
        if (
          next.startMs &&
          !(positioned && Math.abs(av.getCurrentTime() - next.startMs) < 5000)
        )
          seekTo(next.startMs);
        else if (next.startMs) {
          position = next.startMs;
          emit({ type: 'position', positionMs: position });
        }
        if (next.paused) return report({ paused: true });
        run(() => {
          av.play();
          report({ paused: false });
        });
      };

      const open = (url: string, converted: boolean) => {
        try {
          // Another engine's file gives way, as AVPlay plays one at a time.
          if (av.getState() !== 'NONE') {
            av.stop();
            av.close();
          }
          openedBy = self;
          av.open(url);
          av.setListener({
            onbufferingstart: () => report({ waiting: true }),
            onbufferingcomplete: () => report({ waiting: false }),
            onstreamcompleted: () => emit({ type: 'ended' }),
            onerror: (type: string) =>
              emit({ type: 'failed', error: errorMessage(type) }),
            onsubtitlechange: (duration: number, text: string) => {
              const at = position;
              // AVPlay breaks lines with <br> and ends a line, or an empty one, with control characters.
              const line = text
                .replace(/<br\s*\/?>/gi, '\n')
                .replace(/[\0\r]/g, '')
                .trim();
              embeddedCue = line
                ? { startMs: at, endMs: at + Number(duration), text: line }
                : null;
              showText();
            },
          });
          place();
          av.setDisplayMethod('PLAYER_DISPLAY_MODE_LETTER_BOX');
          // Legacy: AVPlay's defaults (10 s of buffer, 20 s timeout) are a
          // long wait on this TV's network stack. Samsung's floor is a 4 s
          // buffer and its recommended timeout range is 3-10 s, so start
          // and resume at 4 s and give up buffering at 8 s, playing what
          // arrived. Refused in some states; the defaults then stand.
          if (__LEGACY_TV__)
            try {
              av.setBufferingParam(
                'PLAYER_BUFFER_FOR_PLAY',
                'PLAYER_BUFFER_SIZE_IN_SECOND',
                4
              );
              av.setBufferingParam(
                'PLAYER_BUFFER_FOR_RESUME',
                'PLAYER_BUFFER_SIZE_IN_SECOND',
                4
              );
              av.setTimeoutForBuffering(8);
            } catch {}
          if (next.source.IsInfiniteStream)
            av.setStreamingProperty('USER_AGENT', liveUserAgent(next.headers));
          // AVPlay starts a trailer's playlist on its smallest size and stays there.
          if (/^https:\/\/[^/]+\.googlevideo\.com\//.test(next.url))
            av.setStreamingProperty(
              'ADAPTIVE_INFO',
              // eslint-disable-next-line lingui/no-unlocalized-strings -- AVPlay's syntax
              'STARTBITRATE=HIGHEST|SKIPBITRATE=LOWEST'
            );
          // Set while idle, a resume buffers once. Not every TV takes it here.
          // A converted file is sought once it is prepared, in onPrepared.
          if (next.startMs && !converted)
            try {
              av.seekTo(
                next.startMs,
                () => {},
                () => (positioned = false)
              );
              positioned = true;
            } catch {}
          // Refused before anything played, so the next engine (the server's own
          // conversion) can take the version rather than the player giving up.
          av.prepareAsync(onPrepared, (error) =>
            emit({
              type: 'unplayable',
              reason: errorMessage(error),
              positionMs: next.startMs || undefined,
            })
          );
        } catch (error) {
          emit({
            type: 'unplayable',
            reason: errorMessage(error),
            positionMs: next.startMs || undefined,
          });
        }
      };

      // The user's preferred track is converted when it needs it, not only
      // the server's default: converting a dub the user will switch away
      // from leaves them nothing to switch to. Otherwise, or when that fails
      // before playback starts, the original opens as before.
      const preferred = preferredAudio(
        next.source,
        audioCodes(next.prefs, next.source)
      );
      const codec = defaultAudioCodec(next.source);
      const ordinal =
        preferred && preferred.codec && CONVERTED_AUDIO.includes(preferred.codec)
          ? preferred.ordinal
          : codec && CONVERTED_AUDIO.includes(codec)
            ? defaultAudioOrdinal(next.source)
            : null;
      if (ordinal === null) open(next.url, false);
      else
        void ensureAudioService()
          .then((up) => {
            if (!up) throw new Error('no audio service');
            return convertTrack(next.url, ordinal, {
              position: () => position,
              playing: () => playing,
              onFail: () => {
                if (file === next) conversionFailed();
              },
            });
          })
          .then(
            (made) => {
              if (file !== next) return made.close();
              conversion = made;
              open(made.mediaUrl, true);
            },
            () => {
              if (file === next) open(next.url, false);
            }
          );

      let rereadTracks = false;
      const tick = setInterval(() => {
        // A seek that never calls back must not starve the poll for long:
        // after 3 s the poll runs anyway (the watchdog frees the queue).
        if (seeking && performance.now() - seekingSince < 3000) return;
        const state = av.getState();
        if (state !== 'PLAYING' && state !== 'PAUSED') return;
        position = av.getCurrentTime();
        positionAt = performance.now();
        playing = state === 'PLAYING';
        if (playing) embedded?.setPlaying(true);
        embedded?.setPosition(position, null);
        emit({ type: 'position', positionMs: position });
        report({ started: true, paused: !playing });
        // Track rows read at prepare can be guesses; read them once playing.
        if (playing && !rereadTracks) {
          rereadTracks = true;
          const heard = tracksOf(av, 'AUDIO');
          if (heard.length !== audioTracks.length) {
            audioTracks = heard;
            textTracks = tracksOf(av, 'TEXT');
            listTracks();
          }
        }
        showText();
      }, TICK_MS);

      // Samsung's rule for an app sent to the background and back.
      const onVisibility = () => {
        try {
          if (document.hidden) av.suspend();
          else av.restore();
        } catch {}
      };
      document.addEventListener('visibilitychange', onVisibility);
      audioControl?.setVolumeChangeListener((volume) =>
        report({ volume: volume / 100 })
      );

      teardown = () => {
        clearInterval(tick);
        file = null;
        conversion?.close();
        conversion = null;
        document.removeEventListener('visibilitychange', onVisibility);
        audioControl?.unsetVolumeChangeListener();
        if (openedBy === self)
          try {
            openedBy = null;
            // While AVPlay is still open, or its subtitle layer can stay on screen.
            av.setSilentSubtitle(true);
            av.setListener({});
            if (!['NONE', 'IDLE'].includes(av.getState())) av.stop();
            av.close();
          } catch {}
        layer?.destroy();
        layer = null;
        stopOwnText();
        stopOwnText = () => {};
        ownCues = [];
        embedded?.close();
        embedded = null;
        shown.remove();
        object = null;
      };
    },
    close() {
      teardown();
      teardown = () => {};
    },
    setPaused: (paused) =>
      run(() => {
        try {
          if (paused) av.pause();
          else av.play();
        } catch {
          // AVPlay refuses a call in some states; the next poll reports the truth.
        }
        position = av.getCurrentTime();
        positionAt = performance.now();
        playing = !paused;
        report({ paused });
      }),
    seek: seekTo,
    setVolume(volume, muted) {
      audioControl?.setVolume(Math.round(volume * 100));
      audioControl?.setMute(muted);
    },
    setAudio: (id) => run(() => selectAudio(Number(id))),
    setSubtitle,
    setSubtitles(next) {
      subtitles = next;
    },
    setSubtitleDelay(ms) {
      delayMs = ms;
      showText();
      layer?.setDelay(ms);
    },
    setStyle({ subtitleStyle, height }) {
      liftHeight = height;
      sizeScale = subtitleScale(subtitleStyle);
      layer?.setHeight(height);
      layer?.setScale(sizeScale);
    },
    // Always beneath the page, which shows it where it draws nothing.
    setFrame(next) {
      frame = next;
      if (object)
        run(() => {
          try {
            place();
          } catch {}
        });
    },
    ...ownLines(() => embedded),
    ownVolume: true,
    // Audio is picked from the settings as AVPlay prepares (see onPrepared).
    picksTracks: true,
  };
};
