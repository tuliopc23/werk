/**
 * Typed client for the optional Werk Account / Sync Plane OpenAPI 3.1 contract.
 * Guest Mode invariant: when no session is stored, `getWerkSyncSession()` returns `null`
 * and zero network requests are ever made to the control plane.
 */

export const WERK_SYNC_STORAGE_KEY = 'werk-sync-session';
export const DEFAULT_WERK_API_URL = 'https://werk-api.late-hat-98f3.workers.dev';

export interface WerkSyncSession {
  apiUrl: string;
  accessToken: string;
  refreshToken?: string;
  deviceId: string;
  vaultCursor: number;
}

export interface SyncVaultItem {
  entityType:
    | 'source'
    | 'profile'
    | 'pref'
    | 'curation'
    | 'collection'
    | 'watch_pointer';
  entityId: string;
  revision: number;
  payload: Record<string, unknown>;
  deletedAt: string | null;
  updatedByDeviceId: string | null;
  updatedAt: string;
}

export interface SyncVaultMutation {
  entityType: SyncVaultItem['entityType'];
  entityId: string;
  baseRevision: number;
  op: 'upsert' | 'delete';
  payload?: Record<string, unknown>;
  updatedAt: string;
}

export interface SyncBootstrapResponse {
  account: {
    userId: string;
    email: string | null;
    displayName: string | null;
  };
  entitlements: {
    tier: 'free' | 'pro' | 'family';
    status: 'active' | 'grace' | 'expired' | 'manual';
    provider: 'manual' | 'web_pix' | 'web_card' | 'app_store' | 'google_play';
    capabilities: {
      vaultSync: boolean;
      handoff: boolean;
      cloudStreaming: boolean;
      aiSubtitles: boolean;
      openui: boolean;
      maxDevices: number;
    };
    currentPeriodEnd: string | null;
  };
  device: {
    id: string;
    name: string;
    platform: string;
    lastSeenAt: string;
    revokedAt: string | null;
    online: boolean;
  } | null;
  vaultCursor: number;
  items: SyncVaultItem[];
  serverTime: string;
}

export interface SyncVaultResponse {
  newCursor: number;
  applied: SyncVaultItem[];
  conflicts: Array<{
    entityType: SyncVaultItem['entityType'];
    entityId: string;
    serverItem: SyncVaultItem;
  }>;
  remoteDeltas: SyncVaultItem[];
}

export interface HandoffPresence {
  deviceId: string;
  name: string;
  platform: string;
  online: boolean;
  lastHeartbeatAt: string;
  epoch: number;
  nowPlayingTitle: string | null;
}

export type HandoffCommand =
  | {
      _tag: 'PlayNow';
      commandId: string;
      targetDeviceId: string;
      epoch: number;
      media: {
        canonicalId: string;
        sourceId?: string;
        itemId: string;
        title: string;
        positionMs: number;
        audioLang?: string;
        subLang?: string;
      };
    }
  | {
      _tag: 'QueueNext';
      commandId: string;
      targetDeviceId: string;
      epoch: number;
      media: {
        canonicalId: string;
        sourceId?: string;
        itemId: string;
        title: string;
        positionMs: number;
        audioLang?: string;
        subLang?: string;
      };
    }
  | {
      _tag: 'RemoteTransport';
      commandId: string;
      targetDeviceId: string;
      epoch: number;
      action:
        | 'play'
        | 'pause'
        | 'seek'
        | 'volume'
        | 'subtitles'
        | 'audio'
        | 'back';
      value?: string | number;
    }
  | {
      _tag: 'PullHere';
      commandId: string;
      targetDeviceId: string;
      epoch: number;
    };

export function getWerkSyncSession(): WerkSyncSession | null {
  try {
    const raw = localStorage.getItem(WERK_SYNC_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<WerkSyncSession>;
    if (!parsed.accessToken || !parsed.deviceId) return null;
    return {
      apiUrl: parsed.apiUrl ?? DEFAULT_WERK_API_URL,
      accessToken: parsed.accessToken,
      refreshToken: parsed.refreshToken,
      deviceId: parsed.deviceId,
      vaultCursor: typeof parsed.vaultCursor === 'number' ? parsed.vaultCursor : 0,
    };
  } catch {
    return null;
  }
}

export function setWerkSyncSession(session: WerkSyncSession | null): void {
  try {
    if (!session) localStorage.removeItem(WERK_SYNC_STORAGE_KEY);
    else localStorage.setItem(WERK_SYNC_STORAGE_KEY, JSON.stringify(session));
  } catch {
    // Ignore storage quota/privacy mode errors
  }
}

async function refreshAccessToken(
  session: WerkSyncSession
): Promise<WerkSyncSession | null> {
  if (!session.refreshToken) return null;
  const res = await fetch(`${session.apiUrl}/v1/auth/refresh`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ refreshToken: session.refreshToken }),
  });
  if (!res.ok) return null;
  const data = (await res.json()) as {
    accessToken: string;
    refreshToken: string;
    deviceId: string;
  };
  const updated: WerkSyncSession = {
    ...session,
    accessToken: data.accessToken,
    refreshToken: data.refreshToken,
    deviceId: data.deviceId,
  };
  setWerkSyncSession(updated);
  return updated;
}

export async function werkSyncFetch<T>(
  path: string,
  init: RequestInit = {},
  sessionOverride?: WerkSyncSession
): Promise<T> {
  const session = sessionOverride ?? getWerkSyncSession();
  if (!session) {
    throw new Error('Werk Account is not signed in');
  }
  const doFetch = (token: string) =>
    fetch(`${session.apiUrl}${path}`, {
      ...init,
      headers: {
        'Content-Type': 'application/json',
        ...(init.headers ?? {}),
        Authorization: `Bearer ${token}`,
      },
    });

  let res = await doFetch(session.accessToken);
  if (res.status === 401 && session.refreshToken) {
    const refreshed = await refreshAccessToken(session);
    if (refreshed) {
      res = await doFetch(refreshed.accessToken);
    }
  }
  if (!res.ok) {
    throw new Error(`Werk Sync API failed (${res.status}) on ${path}`);
  }
  return (await res.json()) as T;
}

export function fetchBootstrap(
  profile: 'full' | 'tv' = 'full',
  sessionOverride?: WerkSyncSession
): Promise<SyncBootstrapResponse> {
  return werkSyncFetch<SyncBootstrapResponse>(
    `/v1/bootstrap?profile=${profile}`,
    { method: 'GET' },
    sessionOverride
  );
}

export function pushVaultSync(
  baseCursor: number,
  mutations: SyncVaultMutation[],
  sessionOverride?: WerkSyncSession
): Promise<SyncVaultResponse> {
  return werkSyncFetch<SyncVaultResponse>(
    '/v1/vault/sync',
    {
      method: 'POST',
      body: JSON.stringify({ baseCursor, mutations }),
    },
    sessionOverride
  );
}

export function fetchHandoffTicket(sessionOverride?: WerkSyncSession): Promise<{
  ticket: string;
  expiresAt: string;
  wsUrl: string;
}> {
  return werkSyncFetch('/v1/handoff/ticket', { method: 'POST' }, sessionOverride);
}

export function listHandoffDevices(
  sessionOverride?: WerkSyncSession
): Promise<HandoffPresence[]> {
  return werkSyncFetch<HandoffPresence[]>(
    '/v1/handoff/devices',
    { method: 'GET' },
    sessionOverride
  );
}

export function dispatchHandoffCommand(
  command: HandoffCommand,
  sessionOverride?: WerkSyncSession
): Promise<{
  commandId: string;
  delivered: boolean;
  fallback: 'live' | 'queued_for_open' | 'duplicate_ignored';
}> {
  return werkSyncFetch(
    '/v1/handoff/command',
    {
      method: 'POST',
      body: JSON.stringify(command),
    },
    sessionOverride
  );
}
