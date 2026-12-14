import { MAX_SEALED, PAIR_TTL_MS, type PairState } from './protocol';

/** The little a relay keeps per code; a Durable Object's storage in production. */
export interface BoxStore {
  get<T>(key: string): Promise<T | undefined>;
  put(key: string, value: unknown): Promise<void>;
  deleteAll(): Promise<void>;
  setAlarm(at: number): Promise<void>;
}

interface Held {
  /** Gone once taken: the relay keeps nothing it no longer needs. */
  sealed: string | null;
  state: PairState;
  expires: number;
}

export type PutResult = 'stored' | 'taken' | 'too-large';

/** One code's box: filled once, emptied once, forgotten when it expires. */
export class PairBox {
  constructor(
    private readonly store: BoxStore,
    private readonly now: () => number = Date.now
  ) {}

  private async held(): Promise<Held | null> {
    const held = await this.store.get<Held>('held');
    if (!held) return null;
    if (held.expires <= this.now()) {
      await this.store.deleteAll();
      return null;
    }
    return held;
  }

  async put(sealed: string): Promise<PutResult> {
    if (!sealed || sealed.length > MAX_SEALED) return 'too-large';
    if (await this.held()) return 'taken';
    const expires = this.now() + PAIR_TTL_MS;
    await this.store.put('held', {
      sealed,
      state: 'waiting',
      expires,
    } satisfies Held);
    await this.store.setAlarm(expires);
    return 'stored';
  }

  /** What was left, the one time it is asked for. */
  async take(): Promise<string | null> {
    const held = await this.held();
    if (!held?.sealed) return null;
    await this.store.put('held', {
      ...held,
      sealed: null,
      state: 'taken',
    } satisfies Held);
    return held.sealed;
  }

  /** Only after a take: the screen says whether the sign-in worked. */
  async finish(ok: boolean): Promise<boolean> {
    const held = await this.held();
    if (held?.state !== 'taken') return false;
    await this.store.put('held', {
      ...held,
      state: ok ? 'signed-in' : 'failed',
    } satisfies Held);
    return true;
  }

  async state(): Promise<PairState> {
    return (await this.held())?.state ?? 'empty';
  }

  /** At expiry. */
  async expire(): Promise<void> {
    await this.store.deleteAll();
  }
}
