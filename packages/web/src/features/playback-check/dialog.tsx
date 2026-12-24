import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import React from 'react';
import { toast } from 'sonner';
import { Button } from '@aiostreams/ui/button';
import { LoadingSpinner } from '@aiostreams/ui/loading-spinner';
import { Modal } from '@aiostreams/ui/modal';
import { relativeTime } from '@/lib/format';
import { useRestoreFocus } from '@/lib/input';
import {
  FULL_QUALITY_MBPS,
  verdict,
  type Check,
  type CheckState,
  type Finding,
  type LastFailure,
} from '@/lib/playback/diagnose';
import { qualityLabel } from '@/lib/playback/quality';
import { settings } from '@/lib/settings';
import { SERVER_TIMEOUT_MS, usePlaybackCheck } from './use-playback-check';

const LuCircleCheck = createWerkIcon('info');
const LuCircleHelp = createWerkIcon('info');
const LuCircleX = createWerkIcon('info');
const LuRefreshCw = createWerkIcon('refresh');
const LuStethoscope = createWerkIcon('info');
const LuTriangleAlert = createWerkIcon('play_arrow');

/* eslint-disable lingui/no-unlocalized-strings -- codec and format names, alike in every language */
const CODEC_NAMES: Record<string, string> = {
  h264: 'H.264',
  hevc: 'HEVC',
  av1: 'AV1',
  vp9: 'VP9',
  vp8: 'VP8',
  mpeg2video: 'MPEG-2',
  vc1: 'VC-1',
  aac: 'AAC',
  mp3: 'MP3',
  opus: 'Opus',
  vorbis: 'Vorbis',
  flac: 'FLAC',
  ac3: 'Dolby Digital',
  eac3: 'Dolby Digital Plus',
  truehd: 'Dolby TrueHD',
  dts: 'DTS',
  pcm_s16le: 'PCM',
  pcm_s24le: 'PCM',
};
/* eslint-enable lingui/no-unlocalized-strings */

const codecName = (codec: string) =>
  CODEC_NAMES[codec.toLowerCase()] ?? codec.toUpperCase();

const nameList = (codecs: string[]) =>
  new Intl.ListFormat(undefined, { type: 'conjunction' }).format([
    ...new Set(codecs.map(codecName)),
  ]);

/** The file's format, as "MKV, HEVC, Dolby Digital Plus". */
function formatLine(last: LastFailure): string {
  return [
    last.container?.split(',')[0]?.toUpperCase(),
    last.video && codecName(last.video),
    last.audio && codecName(last.audio),
  ]
    .filter(Boolean)
    .join(', ');
}

const mbpsText = (mbps: number) =>
  mbps >= 10 ? String(Math.round(mbps)) : mbps.toFixed(1);

/** A quality the dialog can set right away, where a finding suggests one. */
function suggestedCap(finding: Finding): number {
  if (finding.kind === 'speed-below-cap' || finding.kind === 'speed-low')
    return finding.suggest;
  return 0;
}

function causeText(finding: Extract<Finding, { kind: 'failure' }>): string {
  if (finding.old) return t`That was a while ago, so it says little about now.`;
  switch (finding.cause) {
    case 'codec':
      return t`Most likely the format: this device can't decode it, and it was sent as it is.`;
    case 'server':
      return t`Most likely the server, which isn't answering now.`;
    case 'connection':
      return t`Most likely the connection, which is slow right now.`;
    case 'version':
      return t`Everything here checks out, so most likely that version itself. Another version should play.`;
  }
}

/** What a check found, in plain words: a line to lead with and one to explain it. */
export function describe(check: Check): { title: string; detail: string } {
  const { finding } = check;
  switch (finding.kind) {
    case 'checking':
      return check.id === 'server'
        ? { title: t`Server`, detail: t`Asking the server…` }
        : {
            title: t`Connection`,
            detail: t`Measuring the speed from the server…`,
          };
    case 'server-ok': {
      const ms = finding.ms;
      return { title: t`The server answers`, detail: t`In ${ms} ms.` };
    }
    case 'server-slow': {
      const seconds = (finding.ms / 1000).toFixed(1);
      return {
        title: t`The server is slow to answer`,
        detail: t`It took ${seconds} seconds. A busy server, or a long way to it, holds a video up before it starts.`,
      };
    }
    case 'server-signed-out':
      return {
        title: t`The server no longer knows this device`,
        detail: t`Sign out and back in, then try again.`,
      };
    case 'server-error': {
      const status = finding.status;
      return {
        title: t`The server answered with an error`,
        detail: t`Code ${status}. Whoever runs the server can find out more in its logs.`,
      };
    }
    case 'server-no-answer':
      return {
        title: t`The server isn't answering`,
        detail: t`It may be down or restarting, or something between here and the server blocks the way. The app keeps trying on its own.`,
      };
    case 'server-timeout': {
      const seconds = SERVER_TIMEOUT_MS / 1000;
      return {
        title: t`The server didn't answer in time`,
        detail: t`Nothing came back within ${seconds} seconds, so a video wouldn't start either.`,
      };
    }
    case 'device-offline':
      return {
        title: t`This device is offline`,
        detail: t`Connect it to a network, then check again.`,
      };
    case 'decoders-any':
      return {
        title: t`This player opens any file`,
        detail: t`It decodes every format itself, so none needs converting.`,
      };
    case 'decoders-listed': {
      const video = nameList(finding.video);
      const audio = nameList(finding.audio);
      return {
        title: t`This device decodes the usual formats`,
        detail: t`Video: ${video}. Sound: ${audio}. The server converts anything else.`,
      };
    }
    case 'decoders-few': {
      const video = nameList(finding.video) || t`none`;
      const audio = nameList(finding.audio) || t`none`;
      return {
        title: t`This device decodes few formats`,
        detail: t`Without H.264 video or AAC sound, the server has to convert nearly every file. Video: ${video}. Sound: ${audio}.`,
      };
    }
    case 'decoders-missing': {
      const codecs = nameList(finding.codecs);
      if (finding.converted)
        return {
          title: t`The server converted ${codecs}`,
          detail: t`This device can't decode it, so the server sent a format it can. That part worked.`,
        };
      return {
        title: t`This device can't decode ${codecs}`,
        detail: finding.canConvert
          ? t`The version that failed uses it and was sent as it is. Another version in a format this device plays should work.`
          : t`The version that failed uses it, and your account can't have the server convert files. Another version in a format this device plays should work.`,
      };
    }
    case 'speed-ok': {
      const mbps = mbpsText(finding.mbps);
      return {
        title: t`The connection is fast enough`,
        detail: t`About ${mbps} Mbps from the server.`,
      };
    }
    case 'speed-below-cap': {
      const mbps = mbpsText(finding.mbps);
      const cap = qualityLabel(finding.capBps);
      const suggested = qualityLabel(finding.suggest);
      return {
        title: t`The connection is slower than your quality setting`,
        detail: finding.suggest
          ? t`About ${mbps} Mbps from the server, and your setting allows ${cap}. ${suggested} plays smoothly at this speed.`
          : t`About ${mbps} Mbps from the server, and your setting allows ${cap}. Even the lowest quality may stutter at this speed.`,
      };
    }
    case 'speed-low': {
      const mbps = mbpsText(finding.mbps);
      const full = FULL_QUALITY_MBPS;
      const suggested = qualityLabel(finding.suggest);
      return {
        title: t`The connection is slow for full quality`,
        detail: finding.suggest
          ? t`About ${mbps} Mbps from the server, and full-quality files often need ${full} Mbps or more. ${suggested} plays smoothly at this speed.`
          : t`About ${mbps} Mbps from the server, and full-quality files often need ${full} Mbps or more.`,
      };
    }
    case 'speed-unmeasured':
      return {
        title: t`Couldn't measure the connection`,
        detail: finding.saveData
          ? t`The speed test didn't finish. This device is also set to save data, which can slow video down.`
          : t`The speed test didn't finish, which happens when the server doesn't answer.`,
      };
    case 'no-failure':
      return {
        title: t`Nothing has failed here`,
        detail: t`This device hasn't kept a failure to play.`,
      };
    case 'failure': {
      const { last } = finding;
      const title = last.title;
      const when = relativeTime(last.at);
      const format = formatLine(last);
      const message = last.message;
      const cause = causeText(finding);
      const lines = [
        format ? t`${when}, ${format}: ${message}` : t`${when}: ${message}`,
        cause,
      ];
      return {
        title: title ? t`Last failure: ${title}` : t`Last failure`,
        detail: lines.join(' '),
      };
    }
  }
}

const STATE_ICON: Record<CheckState, React.ReactElement> = {
  ok: <LuCircleCheck className="text-[--werk-ok]" />,
  warn: <LuTriangleAlert className="text-[--werk-warn]" />,
  fail: <LuCircleX className="text-[--werk-error]" />,
  unknown: <LuCircleHelp className="text-[--muted]" />,
};

const stateLabel = (state: CheckState) =>
  ({
    ok: t`Fine`,
    warn: t`Worth a look`,
    fail: t`Problem`,
    unknown: t`Unknown`,
  })[state];

function CheckRow({ check }: { check: Check }) {
  const { title, detail } = describe(check);
  const checking = check.finding.kind === 'checking';
  return (
    <li
      data-name={check.id}
      data-state={checking ? 'checking' : check.state}
      className="flex gap-3 rounded-2xl bg-[--werk-surface] p-3"
    >
      <span
        className="mt-0.5 flex size-5 shrink-0 items-center justify-center text-xl"
        role="img"
        aria-label={checking ? t`Checking` : stateLabel(check.state)}
      >
        {checking ? (
          <LoadingSpinner className="size-5" />
        ) : (
          STATE_ICON[check.state]
        )}
      </span>
      <div className="min-w-0 space-y-0.5">
        <p className="font-semibold [overflow-wrap:anywhere]">{title}</p>
        <p className="text-sm text-[--muted] [overflow-wrap:anywhere]">
          {detail}
        </p>
      </div>
    </li>
  );
}

function headline(checks: Check[]): string {
  const found = verdict(checks);
  if (found.kind === 'checking')
    return t`Checking the server, this device and the connection…`;
  if (found.kind === 'fine')
    return t`Everything checks out here. If a video still won't play, try another version of it.`;
  return describe(found.check).title;
}

/** "Why won't it play": a plain check of the server, decoders, connection and the last error. */
export function PlaybackCheckDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose(): void;
}) {
  const restoreFocus = useRestoreFocus(open);
  const { checks, running, again } = usePlaybackCheck(open);
  const cap = checks.map((c) => suggestedCap(c.finding)).find(Boolean) ?? 0;
  const capLabel = qualityLabel(cap);
  return (
    <Modal
      data-ui="dialog"
      data-name="playback-check"
      open={open}
      onOpenChange={(next) => !next && onClose()}
      onCloseAutoFocus={restoreFocus}
      title={t`Why won't it play?`}
      description={
        <span aria-live="polite" data-name="verdict">
          {headline(checks)}
        </span>
      }
      contentClass="max-w-lg"
    >
      <ul className="space-y-2" aria-busy={running}>
        {checks.map((check) => (
          <CheckRow key={check.id} check={check} />
        ))}
      </ul>
      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <Button
          intent="gray-outline"
          className="rounded-full"
          onClick={onClose}
        >
          <Trans>Close</Trans>
        </Button>
        {cap > 0 && (
          <Button
            data-name="use-quality"
            intent="gray-outline"
            className="rounded-full"
            onClick={() => {
              settings.player.quality.write(cap);
              toast.success(t`Quality set to ${capLabel}`);
              again();
            }}
          >
            <Trans>Use {capLabel}</Trans>
          </Button>
        )}
        <Button
          data-name="check-again"
          intent="white"
          className="rounded-full"
          leftIcon={<LuRefreshCw />}
          autoFocus
          onClick={again}
        >
          <Trans>Check again</Trans>
        </Button>
      </div>
    </Modal>
  );
}

/** A button that opens the check, for a screen where something didn't play. */
export function PlaybackCheckButton({
  className,
  intent = 'gray-outline',
}: {
  className?: string;
  intent?: 'gray-outline' | 'white';
}) {
  const [open, setOpen] = React.useState(false);
  return (
    <>
      <Button
        data-name="why-wont-it-play"
        intent={intent}
        className={className ?? 'rounded-full'}
        leftIcon={<LuStethoscope />}
        onClick={() => setOpen(true)}
      >
        <Trans>Why won't it play?</Trans>
      </Button>
      <PlaybackCheckDialog open={open} onClose={() => setOpen(false)} />
    </>
  );
}
