import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  audioServiceReady,
  convertTrack,
  createSession,
  ensureAudioService,
  follow,
  pingService,
  type Fetcher,
  type FailReason,
  type WorkerLike,
  type WorkerReport,
} from './audio-convert.js';

const BASE = 'http://127.0.0.1:2715';
const SESSION = '/audio-transcode/abc';

function reply(body: unknown, status = 200): Response {
  return {
    ok: status < 400,
    status,
    json: async () => body,
  } as unknown as Response;
}

/** A fetcher that answers each route from `routes`, and records the calls. */
function service(routes: Record<string, () => Response | Promise<Response>>) {
  const calls: string[] = [];
  const fetcher: Fetcher = async (url) => {
    calls.push(url);
    const route = Object.keys(routes).find((key) => url.includes(key));
    if (!route) throw new Error(`no route for ${url}`);
    return routes[route]();
  };
  return { calls, fetcher };
}

class FakeWorker implements WorkerLike {
  onmessage: ((event: { data: WorkerReport }) => void) | null = null;
  onerror: (() => void) | null = null;
  messages: unknown[] = [];
  terminated = false;
  postMessage(message: unknown) {
    this.messages.push(message);
  }
  terminate() {
    this.terminated = true;
  }
  report(data: WorkerReport) {
    this.onmessage?.({ data });
  }
}

/** Drives `follow` by hand: each tick is one poll, and the clock is ours. */
function harness(options: { playing?: boolean; position?: number } = {}) {
  const session = {
    id: 'abc',
    path: SESSION,
    format: 'dts' as const,
    bitrate: 224,
    downmix: false,
  };
  let clock = 0;
  let tick: () => void = () => {};
  const workers: FakeWorker[] = [];
  const fails: FailReason[] = [];
  const controls: Array<Record<string, unknown>> = [];
  const { fetcher, calls } = service({
    '/control': () => reply(controls.shift() ?? { g: 0 }),
  });
  const stop = follow({
    session,
    fetcher,
    now: () => clock,
    every: (fn) => {
      tick = fn;
      return () => {};
    },
    makeWorker: () => {
      const worker = new FakeWorker();
      workers.push(worker);
      return worker;
    },
    position: () => options.position ?? 0,
    playing: () => options.playing ?? false,
    onFail: (reason) => fails.push(reason),
  });
  const poll = async () => {
    tick();
    await new Promise((resolve) => setTimeout(resolve, 0));
  };
  return {
    poll,
    stop,
    workers,
    fails,
    controls,
    calls,
    advance: (ms: number) => {
      clock += ms;
    },
  };
}

describe('pingService', () => {
  it('is true while the service answers', async () => {
    const { fetcher, calls } = service({
      '/ping': () => reply({ returnValue: true, service: 'werk-audio' }),
    });
    assert.equal(await pingService(fetcher), true);
    assert.deepEqual(calls, [`${BASE}/ping`]);
  });

  it('is false when nothing listens on the port', async () => {
    const refused: Fetcher = async () => {
      throw new TypeError('connection refused');
    };
    assert.equal(await pingService(refused), false);
  });
});

describe('ensureAudioService', () => {
  it('keeps the answer, and reports it as ready', async () => {
    const { fetcher } = service({
      '/ping': () => reply({ returnValue: true }),
    });
    assert.equal(await ensureAudioService({}, fetcher), true);
    assert.equal(audioServiceReady(), true);
  });

  it('is not ready when it cannot be started', async () => {
    const down: Fetcher = async () => {
      throw new TypeError('connection refused');
    };
    assert.equal(await ensureAudioService({}, down), false);
    assert.equal(audioServiceReady(), false);
  });
});

describe('createSession', () => {
  it('asks for the audio track by its position, with the URL encoded', async () => {
    const source =
      'https://jf.example/Videos/1/stream.mkv?api_key=a&static=true';
    const { fetcher, calls } = service({
      '/audio-transcode-create': () =>
        reply({
          id: 'abc',
          path: SESSION,
          trackIndex: 1,
          downmix: false,
          format: 'dts',
          bitrate: 224,
          returnValue: true,
        }),
    });
    const session = await createSession(source, 1, fetcher);
    const query = new URL(calls[0]).searchParams;
    assert.equal(query.get('url'), source);
    assert.equal(query.get('trackNumber'), '0');
    assert.equal(query.get('trackIndex'), '1');
    assert.equal(query.get('ahead'), '60');
    assert.deepEqual(session, {
      id: 'abc',
      path: SESSION,
      format: 'dts',
      bitrate: 224,
      downmix: false,
    });
  });

  it('fails when the service refuses the file', async () => {
    const { fetcher } = service({
      '/audio-transcode-create': () =>
        reply({ returnValue: false, errorCode: 'AUDIO_TRANSCODE_FAILED' }, 422),
    });
    await assert.rejects(createSession('https://x.example/a.mkv', 0, fetcher));
  });
});

describe('follow', () => {
  it('starts a worker for each new generation, and not again once it has finished', async () => {
    const h = harness({ playing: true });
    h.controls.push({ g: 0 }, { g: 1 });
    await h.poll();
    assert.equal(h.workers.length, 0);
    await h.poll();
    assert.equal(h.workers.length, 1);
    const [worker] = h.workers;
    assert.deepEqual(worker.messages[0], {
      base: BASE,
      path: SESSION,
      g: 1,
      downmix: false,
      format: 'dts',
      bitrate: 224,
      follow: true,
      cpuBudget: 0.95,
    });
    worker.report({ type: 'ready' });
    worker.report({ type: 'progress' });
    worker.report({ ret: 0 });
    assert.equal(worker.terminated, true);
    h.controls.push({ g: 1 });
    await h.poll();
    assert.equal(h.workers.length, 1, 'the finished generation is not redone');
    assert.deepEqual(h.fails, []);
  });

  it('starts a new worker when a seek begins a later generation', async () => {
    const h = harness({ playing: true });
    h.controls.push({ g: 1 });
    await h.poll();
    h.workers[0].report({ ret: 0 });
    h.controls.push({ g: 2 });
    await h.poll();
    assert.equal(h.workers.length, 2);
    assert.equal((h.workers[1].messages[0] as { g: number }).g, 2);
  });

  it('reports a control error once and stops', async () => {
    const h = harness({ playing: true });
    h.controls.push({ g: 1, error: 'slot-overflow' });
    await h.poll();
    await h.poll();
    assert.deepEqual(h.fails, ['failed']);
  });

  it('reports a worker that fails', async () => {
    const h = harness({ playing: true });
    h.controls.push({ g: 1 });
    await h.poll();
    h.workers[0].report({ error: 'Error: io-404', ret: undefined });
    assert.deepEqual(h.fails, ['failed']);
  });

  it('reports a stall only while playback runs, past 30 seconds of no progress', async () => {
    const paused = harness({ playing: false });
    paused.controls.push({ g: 1 });
    await paused.poll();
    paused.advance(60_000);
    paused.controls.push({ g: 1 });
    await paused.poll();
    assert.deepEqual(paused.fails, []);

    const stalled = harness({ playing: true, position: 5000 });
    stalled.controls.push({ g: 1 });
    await stalled.poll();
    stalled.advance(31_000);
    stalled.controls.push({ g: 1 });
    await stalled.poll();
    assert.deepEqual(stalled.fails, ['stalled']);
  });

  it('stops the worker, and reports nothing, once stopped', async () => {
    const h = harness({ playing: true });
    h.controls.push({ g: 1 });
    await h.poll();
    h.stop();
    assert.equal(h.workers[0].terminated, true);
    h.controls.push({ error: 'late' });
    await h.poll();
    assert.deepEqual(h.fails, []);
  });
});

describe('convertTrack', () => {
  it('opens the rewritten file, prepares seeks there, and stops the session on close', async () => {
    const { fetcher, calls } = service({
      '/audio-transcode-create': () =>
        reply({
          id: 'abc',
          path: SESSION,
          format: 'dts',
          bitrate: 224,
          returnValue: true,
        }),
      '/prepare': () => reply({ g: 1 }),
      '/audio-transcode-stop': () => reply({ returnValue: true }),
    });
    const conversion = await convertTrack(
      'https://jf.example/a.mkv',
      0,
      { position: () => 0, playing: () => false, onFail: () => {} },
      fetcher
    );
    assert.equal(conversion.mediaUrl, `${BASE}${SESSION}/media.mkv`);
    await conversion.prepare(20_500);
    assert.ok(calls.includes(`${BASE}${SESSION}/prepare?time=20.5`));
    conversion.close();
    conversion.close();
    assert.ok(calls.includes(`${BASE}/audio-transcode-stop?id=abc`));
    assert.equal(
      calls.filter((url) => url.includes('audio-transcode-stop')).length,
      1,
      'a second close does nothing'
    );
    await assert.rejects(conversion.prepare(1000), /closed/);
  });
});
