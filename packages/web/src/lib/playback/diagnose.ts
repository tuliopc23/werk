/*
 * "Why won't it play": four plain checks, each from what was measured on
 * this device. Kept free of the app's settings and text, so a test runs it
 * and the dialog words each finding.
 */

/** A codec, and whether this device decodes it itself. */
export interface Decoder {
  codec: string;
  plays: boolean;
}

export interface DecoderSupport {
  /** A player of the app's own, which opens any file. */
  any: boolean;
  video: Decoder[];
  audio: Decoder[];
}

/** The last time a video didn't play, as this device kept it. */
export interface LastFailure {
  message: string;
  at: number;
  title: string;
  /** Before anything played, or partway through. */
  stage: 'start' | 'playback';
  container?: string;
  video?: string;
  audio?: string;
  /** The server was converting the file for this device. */
  converted: boolean;
}

export type ServerProbe =
  | { kind: 'pending' }
  | { kind: 'answered'; ms: number }
  /** The server answered, but not as signed in. */
  | { kind: 'signed-out' }
  | { kind: 'error'; status: number }
  | { kind: 'no-answer' }
  | { kind: 'timeout' };

export type SpeedProbe =
  { kind: 'pending' } | { kind: 'measured'; mbps: number } | { kind: 'failed' };

export interface DiagnoseInput {
  /** What the device says of its own network. */
  online: boolean;
  server: ServerProbe;
  decoders: DecoderSupport;
  speed: SpeedProbe;
  /** The most a stream may take, in bits a second; 0 for the original. */
  capBps: number;
  /** The caps the player offers, in bits a second, 0 among them. */
  caps: readonly number[];
  /** The device asks sites to use less data. */
  saveData: boolean;
  /** The account may have the server convert files, which a quality cap needs. */
  canConvert: boolean;
  last: LastFailure | null;
  now: number;
}

export type CheckId = 'server' | 'decoders' | 'connection' | 'last-error';
export type CheckState = 'ok' | 'warn' | 'fail' | 'unknown';

export type Finding =
  | { kind: 'checking' }
  // The server
  | { kind: 'server-ok'; ms: number }
  | { kind: 'server-slow'; ms: number }
  | { kind: 'server-signed-out' }
  | { kind: 'server-error'; status: number }
  | { kind: 'server-no-answer' }
  | { kind: 'server-timeout' }
  | { kind: 'device-offline' }
  // Decoders
  | { kind: 'decoders-any' }
  | { kind: 'decoders-listed'; video: string[]; audio: string[] }
  /** Neither of the codecs most files use: nearly everything is converted. */
  | { kind: 'decoders-few'; video: string[]; audio: string[] }
  /** The last failure's codec, which this device can't decode itself. */
  | {
      kind: 'decoders-missing';
      codecs: string[];
      video: string[];
      audio: string[];
      converted: boolean;
      canConvert: boolean;
    }
  // Connection
  | { kind: 'speed-ok'; mbps: number }
  /** Slower than the quality cap asks; `suggest` is a cap that fits, or 0 for none. */
  | { kind: 'speed-below-cap'; mbps: number; capBps: number; suggest: number }
  /** No cap, and slower than full quality usually needs. */
  | { kind: 'speed-low'; mbps: number; suggest: number }
  | { kind: 'speed-unmeasured'; saveData: boolean }
  // The last error
  | { kind: 'no-failure' }
  | { kind: 'failure'; last: LastFailure; cause: FailureCause; old: boolean };

/** What most likely stopped the last failure, from what the other checks found. */
export type FailureCause = 'codec' | 'server' | 'connection' | 'version';

export interface Check {
  id: CheckId;
  state: CheckState;
  finding: Finding;
}

/** Past this, a server's answer is slow enough to hold a video up. */
export const SLOW_SERVER_MS = 1500;
/** What full quality usually needs, without a cap: a 1080p remux plays at about this. */
export const FULL_QUALITY_MBPS = 25;
/** Below this, even a low quality stutters. */
export const UNUSABLE_MBPS = 1.5;
/** A failure older than this is history, not a lead. */
export const OLD_FAILURE_MS = 7 * 24 * 60 * 60 * 1000;
/** A stream keeps this share of the measured speed spare. */
const HEADROOM = 0.8;

/** The highest cap that fits in a measured speed, keeping room spare; 0 when none does. */
export function capFor(mbps: number, caps: readonly number[]): number {
  const room = mbps * 1e6 * HEADROOM;
  return caps
    .filter((cap) => cap > 0 && cap <= room)
    .reduce((best, cap) => Math.max(best, cap), 0);
}

const playing = (list: Decoder[]) =>
  list.filter((d) => d.plays).map((d) => d.codec);

/** Codecs as a server names them, as this device lists them: H.265 is listed as hevc. */
function normal(codec: string): string {
  const c = codec.toLowerCase();
  if (c === 'h265' || c === 'hvc1' || c === 'hev1') return 'hevc';
  if (c === 'avc' || c === 'avc1') return 'h264';
  if (c === 'dts' || c === 'dca') return 'dts';
  if (c === 'ec-3') return 'eac3';
  if (c === 'ac-3') return 'ac3';
  return c;
}

/** The last failure's codecs that this device doesn't decode. */
export function missingCodecs(
  decoders: DecoderSupport,
  last: LastFailure | null
): string[] {
  if (decoders.any || !last) return [];
  const video = playing(decoders.video);
  const audio = playing(decoders.audio);
  const missing: string[] = [];
  if (last.video && !video.includes(normal(last.video)))
    missing.push(normal(last.video));
  if (last.audio && !audio.includes(normal(last.audio)))
    missing.push(normal(last.audio));
  return missing;
}

function serverCheck(input: DiagnoseInput): Check {
  const id = 'server';
  const { server } = input;
  if (!input.online)
    return { id, state: 'fail', finding: { kind: 'device-offline' } };
  switch (server.kind) {
    case 'pending':
      return { id, state: 'unknown', finding: { kind: 'checking' } };
    case 'answered':
      return server.ms > SLOW_SERVER_MS
        ? { id, state: 'warn', finding: { kind: 'server-slow', ms: server.ms } }
        : { id, state: 'ok', finding: { kind: 'server-ok', ms: server.ms } };
    case 'signed-out':
      return { id, state: 'fail', finding: { kind: 'server-signed-out' } };
    case 'error':
      return {
        id,
        state: 'fail',
        finding: { kind: 'server-error', status: server.status },
      };
    case 'timeout':
      return { id, state: 'fail', finding: { kind: 'server-timeout' } };
    case 'no-answer':
      return { id, state: 'fail', finding: { kind: 'server-no-answer' } };
  }
}

function decoderCheck(input: DiagnoseInput): Check {
  const id = 'decoders';
  const { decoders, last } = input;
  if (decoders.any)
    return { id, state: 'ok', finding: { kind: 'decoders-any' } };
  const video = playing(decoders.video);
  const audio = playing(decoders.audio);
  const missing = missingCodecs(decoders, last);
  if (missing.length && last)
    return {
      id,
      // A server that converted it already made it one this device plays.
      state: last.converted ? 'ok' : 'warn',
      finding: {
        kind: 'decoders-missing',
        codecs: missing,
        video,
        audio,
        converted: last.converted,
        canConvert: input.canConvert,
      },
    };
  if (!video.includes('h264') || !audio.includes('aac'))
    return {
      id,
      state: 'warn',
      finding: { kind: 'decoders-few', video, audio },
    };
  return {
    id,
    state: 'ok',
    finding: { kind: 'decoders-listed', video, audio },
  };
}

function connectionCheck(input: DiagnoseInput): Check {
  const id = 'connection';
  const { speed, capBps, caps } = input;
  if (!input.online)
    return { id, state: 'fail', finding: { kind: 'device-offline' } };
  if (speed.kind === 'pending')
    return { id, state: 'unknown', finding: { kind: 'checking' } };
  if (speed.kind === 'failed')
    return {
      id,
      state: 'unknown',
      finding: { kind: 'speed-unmeasured', saveData: input.saveData },
    };
  const { mbps } = speed;
  // A cap works through the server's conversion, which the account may not have.
  const suggest = input.canConvert ? capFor(mbps, caps) : 0;
  const state: CheckState = mbps < UNUSABLE_MBPS ? 'fail' : 'warn';
  if (capBps > 0) {
    if (mbps * 1e6 * HEADROOM >= capBps)
      return { id, state: 'ok', finding: { kind: 'speed-ok', mbps } };
    return {
      id,
      state,
      finding: { kind: 'speed-below-cap', mbps, capBps, suggest },
    };
  }
  if (mbps >= FULL_QUALITY_MBPS)
    return { id, state: 'ok', finding: { kind: 'speed-ok', mbps } };
  return { id, state, finding: { kind: 'speed-low', mbps, suggest } };
}

function failureCheck(input: DiagnoseInput, others: Check[]): Check {
  const id = 'last-error';
  const { last } = input;
  if (!last) return { id, state: 'ok', finding: { kind: 'no-failure' } };
  const old = input.now - last.at > OLD_FAILURE_MS;
  const failed = (check: CheckId) =>
    others.find((c) => c.id === check)?.state === 'fail';
  const slow = (check: CheckId) =>
    others.find((c) => c.id === check)?.state !== 'ok';
  const cause: FailureCause =
    !last.converted && missingCodecs(input.decoders, last).length
      ? 'codec'
      : failed('server')
        ? 'server'
        : failed('connection') ||
            (last.stage === 'playback' && slow('connection'))
          ? 'connection'
          : 'version';
  return {
    id,
    state: old ? 'ok' : 'warn',
    finding: { kind: 'failure', last, cause, old },
  };
}

/** The four checks, in the order the dialog lists them. */
export function diagnose(input: DiagnoseInput): Check[] {
  const server = serverCheck(input);
  const decoders = decoderCheck(input);
  const connection = connectionCheck(input);
  return [
    server,
    decoders,
    connection,
    failureCheck(input, [server, decoders, connection]),
  ];
}

/**
 * The check that most likely explains it: the first that failed, else the
 * first that warned; none when everything checked out. A check still
 * running leaves it open.
 */
export function verdict(
  checks: Check[]
): { kind: 'checking' } | { kind: 'fine' } | { kind: 'found'; check: Check } {
  const failed = checks.find((c) => c.state === 'fail');
  if (failed) return { kind: 'found', check: failed };
  if (checks.some((c) => c.finding.kind === 'checking'))
    return { kind: 'checking' };
  const warned = checks.find((c) => c.state === 'warn');
  return warned ? { kind: 'found', check: warned } : { kind: 'fine' };
}
