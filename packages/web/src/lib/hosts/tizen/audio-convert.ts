/**
 * Converts the DTS or TrueHD audio that a Samsung TV's own player can't decode
 * to AC-3, on the TV. The packaged service (smart-tv/converter) rewrites the
 * Matroska file with AC-3 in place of the source audio, a worker decodes and
 * encodes it, and AVPlay plays the rewritten file. Nothing runs unless the
 * service answers on the loopback address, so a TV without it plays as before.
 */

export const AUDIO_SERVICE_ID = 'WerkTvClub.AudioService';
const BASE = 'http://127.0.0.1:2715';
const OPERATION = 'http://tizen.org/appcontrol/operation/default';
const PING_MS = 1500;
const CONTROL_MS = 5000;
const PREPARE_MS = 30000;
const START_MS = 5000;
const POLL_MS = 500;
const STALL_MS = 30000;
/** Seconds converted ahead of the playhead. */
const AHEAD_S = 60;

export type ConvertFormat = 'dts' | 'truehd' | 'flac';
export type Fetcher = (url: string, init?: RequestInit) => Promise<Response>;

export interface Session {
  id: string;
  path: string;
  format: ConvertFormat;
  bitrate: number;
  downmix: boolean;
}

export interface WorkerLike {
  onmessage: ((event: { data: WorkerReport }) => void) | null;
  onerror: (() => void) | null;
  postMessage(message: unknown): void;
  terminate(): void;
}

/** What the worker reports: progress, a generation it started, or its result. */
export interface WorkerReport {
  type?: string;
  g?: number;
  ret?: number;
  error?: string;
}

export type MakeWorker = (base: string) => WorkerLike;

/** The TV's app-control and service objects, where it has them. */
interface TizenGlobal {
  application?: { launchAppControl?: unknown; launch?: unknown };
  ApplicationControl?: new (operation: string) => unknown;
}
export interface TvHost {
  /** The `wrt:service` module, which index.html imports as a bridge. */
  __werkWrtService?: { startService?: unknown };
  tizen?: TizenGlobal;
}

let ready = false;

/** Whether the service answered the last time it was asked. */
export function audioServiceReady(): boolean {
  return ready;
}

async function getJson(
  fetcher: Fetcher,
  url: string,
  timeoutMs: number
): Promise<Record<string, unknown>> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetcher(url, {
      cache: 'no-store',
      signal: controller.signal,
    });
    const body = ((await response.json().catch(() => ({}))) ?? {}) as Record<
      string,
      unknown
    >;
    if (!response.ok || body.returnValue === false)
      throw new Error(`audio service ${response.status}`);
    return body;
  } finally {
    clearTimeout(timer);
  }
}

export async function pingService(fetcher: Fetcher = fetch): Promise<boolean> {
  try {
    const body = await getJson(fetcher, `${BASE}/ping`, PING_MS);
    return body.returnValue === true;
  } catch {
    return false;
  }
}

type Callable = (...args: unknown[]) => unknown;

/** Calls a Samsung method with its success and error callbacks, or its promise. */
function invoke(owner: object, method: string, args: unknown[]): Promise<void> {
  const fn = (owner as Record<string, Callable>)[method];
  return new Promise<void>((resolve, reject) => {
    const ok = () => resolve();
    const fail = (error?: unknown) =>
      reject(error ?? new Error(`${method} refused`));
    const result = fn.apply(owner, [...args, ok, fail]);
    if (result && typeof (result as Promise<unknown>).then === 'function')
      (result as Promise<unknown>).then(ok, fail);
  });
}

/** The ways to start a packaged service, in the order the TV's firmware supports them. */
function startAttempts(host: TvHost): (() => Promise<void>)[] {
  const attempts: (() => Promise<void>)[] = [];
  const wrt = host.__werkWrtService;
  if (wrt && typeof wrt.startService === 'function') {
    attempts.push(() => invoke(wrt, 'startService', [AUDIO_SERVICE_ID]));
    attempts.push(() =>
      invoke(wrt, 'startService', [{ id: AUDIO_SERVICE_ID }])
    );
  }
  const app = host.tizen?.application;
  const control = host.tizen?.ApplicationControl;
  if (app && control && typeof app.launchAppControl === 'function')
    attempts.push(() =>
      invoke(app, 'launchAppControl', [
        new control(OPERATION),
        AUDIO_SERVICE_ID,
      ])
    );
  if (app && typeof app.launch === 'function')
    attempts.push(() => invoke(app, 'launch', [AUDIO_SERVICE_ID]));
  return attempts;
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

async function settled(work: Promise<void>, ms: number): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      work,
      new Promise<never>((_, reject) => {
        timer = setTimeout(() => reject(new Error('timed out')), ms);
      }),
    ]);
    return true;
  } catch {
    return false;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Checks the service, starting it when it isn't running. The answer is kept for
 * `audioServiceReady()`, which the page reads when it ranks versions.
 */
export async function ensureAudioService(
  host: TvHost = typeof window === 'undefined'
    ? {}
    : (window as unknown as TvHost),
  fetcher: Fetcher = fetch
): Promise<boolean> {
  if (await pingService(fetcher)) return (ready = true);
  for (const attempt of startAttempts(host)) {
    if (!(await settled(attempt(), START_MS))) continue;
    for (let waited = 0; waited < START_MS; waited += 250) {
      if (await pingService(fetcher)) return (ready = true);
      await sleep(250);
    }
  }
  return (ready = false);
}

export async function createSession(
  url: string,
  audioOrdinal: number,
  fetcher: Fetcher = fetch
): Promise<Session> {
  const query = new URLSearchParams({
    url,
    trackNumber: '0',
    trackIndex: String(audioOrdinal),
    ahead: String(AHEAD_S),
  });
  const body = await getJson(
    fetcher,
    `${BASE}/audio-transcode-create?${query}`,
    PREPARE_MS
  );
  if (typeof body.id !== 'string' || typeof body.path !== 'string')
    throw new Error('audio service returned no session');
  return {
    id: body.id,
    path: body.path,
    format: String(body.format) as ConvertFormat,
    bitrate: Number(body.bitrate),
    downmix: body.downmix === true,
  };
}

async function control(
  session: Session,
  seconds: number,
  fetcher: Fetcher
): Promise<{ g: number; error?: string }> {
  const body = await getJson(
    fetcher,
    `${BASE}${session.path}/control?time=${seconds}`,
    CONTROL_MS
  );
  return {
    g: Number(body.g) || 0,
    error:
      typeof body.error === 'string' && body.error ? body.error : undefined,
  };
}

function spawnWorker(base: string): WorkerLike {
  const source = `importScripts(${JSON.stringify(`${base}/audio-transcode/assets/worker.js`)});`;
  const url = URL.createObjectURL(
    new Blob([source], { type: 'application/javascript' })
  );
  try {
    return new Worker(url) as unknown as WorkerLike;
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** Why a conversion stopped: the service or worker failed, stalled, or went quiet. */
export type FailReason = 'failed' | 'stalled' | 'unreachable';

export interface Playback {
  /** Where AVPlay is, in ms. */
  position: () => number;
  /** Whether AVPlay is playing on (a stall only counts while it is). */
  playing: () => boolean;
  /** Called once, when the conversion stops working. */
  onFail: (reason: FailReason) => void;
}

interface FollowOptions extends Playback {
  session: Session;
  fetcher?: Fetcher;
  makeWorker?: MakeWorker;
  every?: (tick: () => void, ms: number) => () => void;
  now?: () => number;
}

/**
 * Follows a session's generations. The service starts one each time AVPlay
 * reads the file from a new place, and a single worker decodes every one of
 * them in turn, so the worker is only started when a generation it hasn't done
 * appears. Returns the function that stops it.
 */
export function follow(options: FollowOptions): () => void {
  const {
    session,
    fetcher = fetch,
    makeWorker = spawnWorker,
    now = () => performance.now(),
    every = (tick, ms) => {
      const id = setInterval(tick, ms);
      return () => clearInterval(id);
    },
  } = options;
  let stopped = false;
  let busy = false;
  let generation = 0;
  let finished = 0;
  let worker: WorkerLike | null = null;
  let workerGeneration = 0;
  let lastProgress = now();
  let lastTime = -1;
  let cancelTimer: () => void = () => {};

  const halt = () => {
    stopped = true;
    cancelTimer();
    worker?.terminate();
    worker = null;
  };
  const fail = (reason: FailReason) => {
    if (stopped) return;
    halt();
    options.onFail(reason);
  };

  const startWorker = (g: number) => {
    const next = makeWorker(BASE);
    next.onerror = () => fail('failed');
    next.onmessage = ({ data }) => {
      if (stopped || worker !== next) return;
      if (data.type === 'generation')
        return void (workerGeneration = data.g ?? 0);
      if (data.type === 'ready' || data.type === 'progress') return;
      if (data.error || data.ret !== 0) return fail('failed');
      // The file's end: a later seek starts a new generation and worker.
      finished = workerGeneration;
      next.terminate();
      worker = null;
    };
    worker = next;
    workerGeneration = g;
    next.postMessage({
      base: BASE,
      path: session.path,
      g,
      downmix: session.downmix,
      format: session.format,
      bitrate: session.bitrate,
      follow: true,
      // A decoder that keeps up with playback is enough: the service buffers ahead.
      cpuBudget: 0.95,
    });
  };

  const tick = async () => {
    try {
      const seconds = Math.max(0, options.position()) / 1000;
      const result = await control(session, seconds, fetcher);
      if (stopped) return;
      if (result.error) return fail('failed');
      const playing = options.playing();
      if (!playing || seconds !== lastTime) lastProgress = now();
      lastTime = seconds;
      if (result.g && result.g !== generation) {
        generation = result.g;
        lastProgress = now();
      }
      if (result.g && !worker && result.g !== finished) startWorker(result.g);
      if (playing && now() - lastProgress > STALL_MS) fail('stalled');
    } catch {
      fail('unreachable');
    }
  };

  cancelTimer = every(() => {
    if (busy || stopped) return;
    busy = true;
    void tick().finally(() => {
      busy = false;
    });
  }, POLL_MS);
  return () => {
    if (!stopped) halt();
  };
}

export interface Conversion {
  /** The rewritten file, which AVPlay opens in place of the original. */
  readonly mediaUrl: string;
  /** Converts the audio at `ms` before AVPlay seeks there. */
  prepare(ms: number): Promise<void>;
  /** Stops the worker and the service's session. */
  close(): void;
}

/** Opens a session on the service for a file's audio track, and follows it. */
export async function convertTrack(
  url: string,
  audioOrdinal: number,
  playback: Playback,
  fetcher: Fetcher = fetch,
  makeWorker: MakeWorker = spawnWorker
): Promise<Conversion> {
  const session = await createSession(url, audioOrdinal, fetcher);
  const stopFollowing = follow({ ...playback, session, fetcher, makeWorker });
  let closed = false;
  return {
    mediaUrl: `${BASE}${session.path}/media.mkv`,
    async prepare(ms) {
      if (closed) throw new Error('the audio conversion is closed');
      await getJson(
        fetcher,
        `${BASE}${session.path}/prepare?time=${ms / 1000}`,
        PREPARE_MS
      );
    },
    close() {
      if (closed) return;
      closed = true;
      stopFollowing();
      void getJson(
        fetcher,
        `${BASE}/audio-transcode-stop?id=${encodeURIComponent(session.id)}`,
        CONTROL_MS
      ).catch(() => {});
    },
  };
}
