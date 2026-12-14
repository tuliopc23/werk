import { readCredentials } from '@/lib/jellyfin/credentials';
import { endSession } from '@/lib/jellyfin/session';
import { findServer, type SavedServer } from '@/lib/jellyfin/servers';
import { holdSignIn, type Received } from '@/lib/pairing/client';

/** The server the phone named, as this screen reaches it; the phone hears if it can't. */
export async function resolvePaired(received: Received): Promise<SavedServer> {
  try {
    return await findServer(received.payload.base);
  } catch (err) {
    await received.report(false);
    throw err;
  }
}

/**
 * Readies `server` to open on the phone's account: whoever was signed in there
 * on this screen is signed out, and the phone's sign-in waits in memory for
 * the session to use.
 */
export function holdPaired(server: SavedServer, received: Received): void {
  const stored = readCredentials(server.base);
  if (stored) endSession(server.base, stored.token);
  const { username, password } = received.payload;
  holdSignIn(server.base, { username, password, report: received.report });
}

/** Signs in with what the phone sent, telling it how that went. */
export async function signInPaired(
  signIn: (username: string, password: string) => Promise<void>,
  held: {
    username: string;
    password: string;
    report(ok: boolean): Promise<void>;
  },
  describe: (err: unknown) => string
): Promise<void> {
  try {
    await signIn(held.username, held.password);
  } catch (err) {
    await held.report(false);
    throw new Error(describe(err));
  }
  await held.report(true);
}
