import React from 'react';
import {
  ConnectionError,
  JellyfinError,
  type JellyfinClient,
} from '@/lib/jellyfin/client';
import { useSession } from '@/lib/jellyfin/session';
import { decoderSupport } from '@/lib/playback/device-profile';
import {
  diagnose,
  type Check,
  type ServerProbe,
  type SpeedProbe,
} from '@/lib/playback/diagnose';
import { useLastFailure } from '@/lib/playback/last-failure';
import { mayConvert } from '@/lib/playback/quality';
import { QUALITIES, settings, useSetting } from '@/lib/settings';

/** Past this, the server counts as not answering, as a video wouldn't start either. */
export const SERVER_TIMEOUT_MS = 8_000;
/** How long the speed test reads for, once the server starts sending. */
const SPEED_READ_MS = 5_000;
/** The most the test asks for; the server sends at most 10 MB. */
const SPEED_BYTES = 10 * 1024 * 1024;
/** Fewer bytes than this say too little to measure from. */
const SPEED_MIN_BYTES = 128 * 1024;

/** Calls `run` with a signal that ends with `outer`, or after `ms`; says which ended it. */
async function withTimeout<T>(
  outer: AbortSignal,
  ms: number,
  run: (signal: AbortSignal) => Promise<T>
): Promise<{ value: T } | { timedOut: true }> {
  const inner = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    inner.abort();
  }, ms);
  const stop = () => inner.abort();
  outer.addEventListener('abort', stop);
  try {
    return { value: await run(inner.signal) };
  } catch (error) {
    if (timedOut) return { timedOut: true };
    throw error;
  } finally {
    clearTimeout(timer);
    outer.removeEventListener('abort', stop);
  }
}

/** Asks the server something that needs this device signed in, and times the answer. */
export async function probeServer(
  client: JellyfinClient,
  signal: AbortSignal
): Promise<ServerProbe> {
  const started = performance.now();
  try {
    const answer = await withTimeout(signal, SERVER_TIMEOUT_MS, (inner) =>
      client.request('GET', '/System/Info', { signal: inner })
    );
    if ('timedOut' in answer) return { kind: 'timeout' };
    return { kind: 'answered', ms: Math.round(performance.now() - started) };
  } catch (error) {
    if (signal.aborted) throw error;
    if (error instanceof ConnectionError) return { kind: 'no-answer' };
    if (error instanceof JellyfinError)
      return error.status === 401 || error.status === 403
        ? { kind: 'signed-out' }
        : { kind: 'error', status: error.status };
    return { kind: 'no-answer' };
  }
}

/**
 * The speed from the server to here, in megabits a second: as much of a test
 * file as arrives in a few seconds, timed from its first byte so the wait for
 * an answer doesn't count.
 */
export async function measureSpeed(
  client: JellyfinClient,
  signal: AbortSignal
): Promise<number> {
  const res = await fetch(
    client.url('/Playback/BitrateTest', { Size: SPEED_BYTES }),
    {
      headers: { Authorization: client.authorization },
      cache: 'no-store',
      signal,
    }
  );
  if (!res.ok) throw new JellyfinError(res.status, res.statusText);
  const started = performance.now();
  let bytes = 0;
  const reader = res.body?.getReader();
  if (!reader) {
    bytes = (await res.arrayBuffer()).byteLength;
  } else {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      bytes += value.byteLength;
      if (performance.now() - started > SPEED_READ_MS) {
        void reader.cancel().catch(() => {});
        break;
      }
    }
  }
  const seconds = (performance.now() - started) / 1000;
  if (bytes < SPEED_MIN_BYTES || seconds <= 0)
    throw new Error('Too little arrived to measure');
  return (bytes * 8) / seconds / 1e6;
}

function useOnline(): boolean {
  return React.useSyncExternalStore(
    (changed) => {
      window.addEventListener('online', changed);
      window.addEventListener('offline', changed);
      return () => {
        window.removeEventListener('online', changed);
        window.removeEventListener('offline', changed);
      };
    },
    () => navigator.onLine
  );
}

const savesData = () =>
  !!(navigator as Navigator & { connection?: { saveData?: boolean } })
    .connection?.saveData;

/** The four checks, run while `open` and again on `again`. */
export function usePlaybackCheck(open: boolean): {
  checks: Check[];
  running: boolean;
  again(): void;
} {
  const { client, user } = useSession();
  const [cap] = useSetting(settings.player.quality);
  const last = useLastFailure();
  const online = useOnline();
  const [server, setServer] = React.useState<ServerProbe>({ kind: 'pending' });
  const [speed, setSpeed] = React.useState<SpeedProbe>({ kind: 'pending' });
  const [run, setRun] = React.useState(0);

  React.useEffect(() => {
    if (!open) return;
    const stop = new AbortController();
    setServer({ kind: 'pending' });
    setSpeed({ kind: 'pending' });
    void (async () => {
      try {
        const answer = await probeServer(client, stop.signal);
        setServer(answer);
        // Without an answer there's nothing to measure against.
        if (answer.kind !== 'answered') return setSpeed({ kind: 'failed' });
        const mbps = await measureSpeed(client, stop.signal);
        setSpeed({ kind: 'measured', mbps });
      } catch {
        if (!stop.signal.aborted) setSpeed({ kind: 'failed' });
      }
    })();
    return () => stop.abort();
  }, [open, run, client]);

  // Asked again each time it opens or runs, as a player chosen since can change it.
  const decoders = React.useMemo(
    () => decoderSupport(),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `open` and `run` ask again
    [open, run]
  );
  const checks = diagnose({
    online,
    server,
    decoders,
    speed,
    capBps: cap,
    caps: QUALITIES,
    saveData: savesData(),
    canConvert: mayConvert(user),
    last,
    now: Date.now(),
  });
  return {
    checks,
    running: server.kind === 'pending' || speed.kind === 'pending',
    again: React.useCallback(() => setRun((n) => n + 1), []),
  };
}
