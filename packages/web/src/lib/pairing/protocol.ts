/*
 * Setting up a screen with a phone. The screen shows a code; the phone seals
 * the server and sign-in under a key derived from that code and leaves it with
 * a relay, which only ever sees the code's id and the sealed bytes. The screen
 * takes it once, signs in, and says how that went.
 */

/** A code's id: 16 bytes, base64url. */
export const PAIR_ID = /^[A-Za-z0-9_-]{22}$/;
/** How long a code and what was left under it last. */
export const PAIR_TTL_MS = 5 * 60_000;
/** Far more than a server, a name and a password sealed. */
export const MAX_SEALED = 4096;

/** What the relay says of a code, for the phone. */
export type PairState =
  /** Nothing left yet, or it expired. */
  | 'empty'
  /** Left, not taken yet. */
  | 'waiting'
  /** The screen took it and is signing in. */
  | 'taken'
  | 'signed-in'
  | 'failed';

/** What the phone seals for the screen. */
export interface PairPayload {
  v: 1;
  /** The server's API base, as the phone found it. */
  base: string;
  name: string;
  logo: string | null;
  username: string;
  password: string;
  /** The phone's device settings, when it chose to copy them. */
  settings?: PairSettings;
}

export interface PairSettings {
  theme?: 'system' | 'light' | 'dark';
  sound?: boolean;
  quality?: number;
  back?: 'stop' | 'minimise';
  dialogueBoost?: number;
  nightMode?: boolean;
}
