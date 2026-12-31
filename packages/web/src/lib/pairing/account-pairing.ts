/**
 * Optional Werk Account zero-paste QR pairing client (sibling to `werk-pair-2` guest relay).
 * Leaves the existing guest E2EE pairing flow untouched.
 */
import {
  DEFAULT_WERK_API_URL,
  fetchBootstrap,
  setWerkSyncSession,
  type SyncBootstrapResponse,
  type WerkSyncSession,
} from '@/lib/sync/client';

export type AccountPairingPlatform =
  | 'ios'
  | 'ipados'
  | 'macos'
  | 'tvos'
  | 'android'
  | 'android_tv'
  | 'tizen'
  | 'webos'
  | 'windows'
  | 'linux'
  | 'web';

export interface StartedAccountPairing {
  code: string;
  expiresAt: string;
  verifyUrl: string;
}

export type AccountPairingPollResult =
  | { status: 'pending' | 'claimed' | 'expired' }
  | {
      status: 'approved';
      session: WerkSyncSession;
      bootstrap: SyncBootstrapResponse;
    };

export async function startAccountPairing(opts: {
  deviceName: string;
  platform: AccountPairingPlatform;
  apiUrl?: string;
}): Promise<StartedAccountPairing> {
  const apiUrl = opts.apiUrl ?? DEFAULT_WERK_API_URL;
  const res = await fetch(`${apiUrl}/v1/pairing/start`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      mode: 'account_link',
      deviceName: opts.deviceName,
      platform: opts.platform,
    }),
  });
  if (!res.ok) {
    throw new Error(`Could not start account pairing (${res.status})`);
  }
  return (await res.json()) as StartedAccountPairing;
}

export async function pollAccountPairing(opts: {
  code: string;
  profile?: 'full' | 'tv';
  apiUrl?: string;
}): Promise<AccountPairingPollResult> {
  const apiUrl = opts.apiUrl ?? DEFAULT_WERK_API_URL;
  const res = await fetch(
    `${apiUrl}/v1/pairing/${encodeURIComponent(opts.code.toUpperCase())}/poll`,
    { method: 'GET' }
  );
  if (!res.ok) {
    throw new Error(`Could not poll pairing code (${res.status})`);
  }
  const data = (await res.json()) as {
    status: 'pending' | 'approved' | 'claimed' | 'expired';
    deviceId?: string;
    accessToken?: string;
    refreshToken?: string;
  };
  if (data.status !== 'approved' || !data.deviceId || !data.accessToken) {
    return { status: data.status === 'approved' ? 'expired' : data.status };
  }

  const session: WerkSyncSession = {
    apiUrl,
    accessToken: data.accessToken,
    refreshToken: data.refreshToken,
    deviceId: data.deviceId,
    vaultCursor: 0,
  };
  setWerkSyncSession(session);
  const bootstrap = await fetchBootstrap(opts.profile ?? 'full', session);
  const hydrated: WerkSyncSession = {
    ...session,
    vaultCursor: bootstrap.vaultCursor,
  };
  setWerkSyncSession(hydrated);
  return { status: 'approved', session: hydrated, bootstrap };
}
