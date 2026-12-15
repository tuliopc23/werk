import { codeKeys, seal, unseal } from '@/lib/party/crypto';
import { newCode, normaliseCode, formatCode } from '@/lib/party/invite';
import {
  PAIR_ID,
  PAIR_TTL_MS,
  type PairPayload,
  type PairState,
} from './protocol';

/*
 * Both ends of setting up a screen with a phone. Polls rather than holding a
 * socket open, as 2020 TVs and sleeping phones drop sockets quietly.
 */

const SALT = new TextEncoder().encode('werk-pair-2');
/** Both ends must agree, so pairing is only offered with WebCrypto. */
const ITERATIONS = 600_000;
const POLL_MS = 2_000;
const REQUEST_MS = 10_000;

export const pairRelay = (): string | null => __PAIR_RELAY__;

/** Where the phone goes: this app's own address on the web, or the build's. */
export function pairPage(): string | null {
  if (__WERK_URL__) return __WERK_URL__;
  const { protocol, origin, pathname } = window.location;
  if (protocol !== 'https:' && protocol !== 'http:') return null;
  return origin + pathname.replace(/index\.html$/, '').replace(/\/+$/, '');
}

/** Pairing needs a relay, a page a phone can open, and WebCrypto. */
export const canPair = () =>
  !!globalThis.crypto?.subtle && !!pairRelay() && !!pairPage();

let last: { code: string; keys: ReturnType<typeof codeKeys> } | null = null;

/** Deriving is slow, and sending and following a code both need it. */
function pairKeys(code: string) {
  if (last?.code !== code)
    last = { code, keys: codeKeys(code, SALT, ITERATIONS) };
  return last.keys;
}

export { newCode as newPairCode, normaliseCode as normalisePairCode };
export const formatPairCode = formatCode;

/**
 * The address in the QR code: the phone's page with the code. It carries no
 * server, as a link that filled one in would let anyone send a phone to a
 * look-alike server's sign-in.
 */
export function pairLink(code: string): string {
  const params = new URLSearchParams({ c: code });
  return `${pairPage()}/#/pair?${params.toString()}`;
}

/** What the phone's page was opened with. A server in the link is ignored. */
export function readPairLink(hash: string): { code: string } {
  const query = hash.split('?')[1] ?? '';
  const params = new URLSearchParams(query);
  return { code: normaliseCode(params.get('c') ?? '') ?? '' };
}

export const isPairLink = (hash: string) => /^#\/pair(\?|$)/.test(hash);

async function call(
  path: string,
  init?: RequestInit & { signal?: AbortSignal }
): Promise<Response> {
  const relay = pairRelay();
  if (!relay) throw new Error('No relay');
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), REQUEST_MS);
  const outer = init?.signal;
  const stop = () => controller.abort();
  outer?.addEventListener('abort', stop);
  try {
    return await fetch(`${relay}${path}`, {
      ...init,
      signal: controller.signal,
      headers: init?.body ? { 'Content-Type': 'application/json' } : undefined,
    });
  } finally {
    clearTimeout(timer);
    outer?.removeEventListener('abort', stop);
  }
}

const sleep = (ms: number, signal?: AbortSignal) =>
  new Promise<void>((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener('abort', () => {
      clearTimeout(timer);
      resolve();
    });
  });

export type SendResult = 'sent' | 'used' | 'unreachable';

/** The phone's side: seal it under the code and leave it with the relay. */
export async function sendPairing(
  code: string,
  payload: PairPayload
): Promise<SendResult> {
  const { id, key } = await pairKeys(code);
  try {
    const res = await call(`/v1/${id}`, {
      method: 'PUT',
      body: JSON.stringify({ sealed: seal(key, payload) }),
    });
    if (res.status === 201) return 'sent';
    return res.status === 409 ? 'used' : 'unreachable';
  } catch {
    return 'unreachable';
  }
}

/** The phone follows what the screen does with it, until it ends or `signal` stops it. */
export async function followPairing(
  code: string,
  onState: (state: PairState) => void,
  signal: AbortSignal
): Promise<void> {
  const { id } = await pairKeys(code);
  const until = Date.now() + PAIR_TTL_MS;
  while (!signal.aborted && Date.now() < until) {
    try {
      const res = await call(`/v1/${id}/status`, { signal });
      if (res.ok) {
        const { state } = (await res.json()) as { state: PairState };
        onState(state);
        if (state === 'signed-in' || state === 'failed') return;
      }
    } catch {}
    await sleep(POLL_MS, signal);
  }
}

export interface Received {
  payload: PairPayload;
  /** Tells the phone how signing in went. */
  report(ok: boolean): Promise<void>;
}

function isPayload(value: unknown): value is PairPayload {
  const p = value as PairPayload | null;
  return (
    p?.v === 1 &&
    typeof p.base === 'string' &&
    /^https?:\/\//.test(p.base) &&
    typeof p.username === 'string' &&
    typeof p.password === 'string' &&
    typeof p.name === 'string'
  );
}

/**
 * The screen's side: waits for the phone, until the code expires (null) or
 * `signal` stops it. What the relay holds is taken the moment it is read.
 */
export async function receivePairing(
  code: string,
  signal: AbortSignal
): Promise<Received | null> {
  const { id, key } = await pairKeys(code);
  if (!PAIR_ID.test(id)) return null;
  const until = Date.now() + PAIR_TTL_MS;
  while (!signal.aborted && Date.now() < until) {
    try {
      const res = await call(`/v1/${id}`, { signal });
      if (res.status === 200) {
        const { sealed } = (await res.json()) as { sealed: string };
        const payload = unseal<unknown>(key, sealed);
        // Anything not sealed with this code's key was never from the phone.
        if (isPayload(payload))
          return {
            payload,
            report: async (ok) => {
              await call(`/v1/${id}/result`, {
                method: 'POST',
                body: JSON.stringify({ ok }),
              }).catch(() => undefined);
            },
          };
      }
    } catch {}
    await sleep(POLL_MS, signal);
  }
  return null;
}

/*
 * A sign-in that arrived by phone, held in memory only until the session for
 * its server opens and uses it.
 */
export interface HeldSignIn {
  username: string;
  password: string;
  /** Tells the phone how it went. */
  report(ok: boolean): Promise<void>;
}

let held: (HeldSignIn & { base: string }) | null = null;
let heldTimer: ReturnType<typeof setTimeout> | null = null;
/** A held sign-in nobody takes is dropped, so a password never lingers. */
const HOLD_MS = 60_000;

export function holdSignIn(base: string, signIn: HeldSignIn) {
  held = { base, ...signIn };
  if (heldTimer) clearTimeout(heldTimer);
  heldTimer = setTimeout(() => {
    held = null;
    heldTimer = null;
  }, HOLD_MS);
}

export function takeSignIn(base: string): HeldSignIn | null {
  if (held?.base !== base) return null;
  const { username, password, report } = held;
  held = null;
  if (heldTimer) clearTimeout(heldTimer);
  heldTimer = null;
  return { username, password, report };
}
