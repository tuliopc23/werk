/*
 * The pairing relay as a Cloudflare Worker: one Durable Object per code id,
 * so a code is filled and taken in one place, in order. Deployed on its own
 * (wrangler.pair.jsonc), apart from the web app. Not part of the app bundle.
 */
import { PairBox, type BoxStore } from './box';
import { handlePair, tooMany } from './relay-http';
import { PAIR_ID } from './protocol';

/* Just the parts of the Workers runtime used here. */
interface DurableObjectStorage extends BoxStore {
  get<T>(key: string): Promise<T | undefined>;
}
interface DurableObjectState {
  storage: DurableObjectStorage;
}
interface DurableObjectStub {
  fetch(request: Request): Promise<Response>;
}
interface DurableObjectNamespace {
  idFromName(name: string): unknown;
  get(id: unknown): DurableObjectStub;
}
interface Env {
  PAIR_BOX: DurableObjectNamespace;
  PAIR_LIMIT: {
    limit(options: { key: string }): Promise<{ success: boolean }>;
  };
}

export class PairBoxObject {
  private readonly box: PairBox;
  constructor(state: DurableObjectState) {
    this.box = new PairBox(state.storage);
  }
  fetch(request: Request): Promise<Response> {
    return handlePair(request, () => this.box);
  }
  alarm(): Promise<void> {
    return this.box.expire();
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method !== 'OPTIONS') {
      const key = request.headers.get('cf-connecting-ip') ?? '';
      if (!(await env.PAIR_LIMIT.limit({ key })).success) return tooMany();
    }
    const id = /^\/v1\/([^/]+)/.exec(new URL(request.url).pathname)?.[1];
    // Preflights and bad paths are answered here, without waking an object.
    if (!id || !PAIR_ID.test(id) || request.method === 'OPTIONS')
      return handlePair(request, () => {
        throw new Error('no box');
      });
    return env.PAIR_BOX.get(env.PAIR_BOX.idFromName(id)).fetch(request);
  },
};
