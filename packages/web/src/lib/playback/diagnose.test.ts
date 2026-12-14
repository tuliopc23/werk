import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  capFor,
  diagnose,
  missingCodecs,
  verdict,
  OLD_FAILURE_MS,
  type DecoderSupport,
  type DiagnoseInput,
  type LastFailure,
} from './diagnose';

const CAPS = [
  0, 20_000_000, 10_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000,
];
const NOW = 1_800_000_000_000;

const browser: DecoderSupport = {
  any: false,
  video: [
    { codec: 'h264', plays: true },
    { codec: 'hevc', plays: false },
    { codec: 'av1', plays: true },
  ],
  audio: [
    { codec: 'aac', plays: true },
    { codec: 'eac3', plays: false },
  ],
};

const failure = (extra: Partial<LastFailure> = {}): LastFailure => ({
  message: 'Playback failed',
  at: NOW - 60_000,
  title: 'Dune',
  stage: 'start',
  container: 'mkv',
  video: 'hevc',
  audio: 'eac3',
  converted: false,
  ...extra,
});

const input = (extra: Partial<DiagnoseInput> = {}): DiagnoseInput => ({
  online: true,
  server: { kind: 'answered', ms: 120 },
  decoders: browser,
  speed: { kind: 'measured', mbps: 80 },
  capBps: 0,
  caps: CAPS,
  saveData: false,
  canConvert: true,
  last: null,
  now: NOW,
  ...extra,
});

const byId = (checks: ReturnType<typeof diagnose>, id: string) =>
  checks.find((c) => c.id === id)!;

test('a healthy device checks out', () => {
  const checks = diagnose(input());
  assert.deepEqual(
    checks.map((c) => [c.id, c.state]),
    [
      ['server', 'ok'],
      ['decoders', 'ok'],
      ['connection', 'ok'],
      ['last-error', 'ok'],
    ]
  );
  assert.deepEqual(verdict(checks), { kind: 'fine' });
});

test('the server: slow, signed out, failing, silent', () => {
  const slow = byId(
    diagnose(input({ server: { kind: 'answered', ms: 2400 } })),
    'server'
  );
  assert.equal(slow.state, 'warn');
  assert.equal(slow.finding.kind, 'server-slow');
  assert.equal(
    byId(diagnose(input({ server: { kind: 'signed-out' } })), 'server').finding
      .kind,
    'server-signed-out'
  );
  assert.deepEqual(
    byId(diagnose(input({ server: { kind: 'error', status: 502 } })), 'server')
      .finding,
    { kind: 'server-error', status: 502 }
  );
  const silent = diagnose(input({ server: { kind: 'timeout' } }));
  assert.equal(byId(silent, 'server').state, 'fail');
  const found = verdict(silent);
  assert.equal(found.kind === 'found' && found.check.id, 'server');
});

test('an offline device is the answer, ahead of the rest', () => {
  const checks = diagnose(input({ online: false }));
  assert.equal(byId(checks, 'server').finding.kind, 'device-offline');
  assert.equal(byId(checks, 'connection').finding.kind, 'device-offline');
  const found = verdict(checks);
  assert.equal(found.kind === 'found' && found.check.id, 'server');
});

test('a check still running leaves the verdict open unless another failed', () => {
  const pending = diagnose(input({ speed: { kind: 'pending' } }));
  assert.equal(byId(pending, 'connection').state, 'unknown');
  assert.deepEqual(verdict(pending), { kind: 'checking' });
  const failedFirst = diagnose(
    input({ speed: { kind: 'pending' }, server: { kind: 'no-answer' } })
  );
  assert.equal(verdict(failedFirst).kind, 'found');
});

test('decoders: a player of its own opens anything; few codecs warn', () => {
  assert.equal(
    byId(
      diagnose(input({ decoders: { any: true, video: [], audio: [] } })),
      'decoders'
    ).finding.kind,
    'decoders-any'
  );
  const few = byId(
    diagnose(
      input({
        decoders: {
          any: false,
          video: [{ codec: 'h264', plays: false }],
          audio: [{ codec: 'aac', plays: true }],
        },
      })
    ),
    'decoders'
  );
  assert.equal(few.state, 'warn');
  assert.equal(few.finding.kind, 'decoders-few');
});

test("the last failure's codec, sent as it is, is the likely cause", () => {
  const last = failure();
  assert.deepEqual(missingCodecs(browser, last), ['hevc', 'eac3']);
  assert.deepEqual(
    missingCodecs(browser, failure({ video: 'H265', audio: 'aac' })),
    ['hevc']
  );
  const checks = diagnose(input({ last }));
  const decoders = byId(checks, 'decoders');
  assert.equal(decoders.state, 'warn');
  assert.deepEqual(
    decoders.finding.kind === 'decoders-missing' && decoders.finding.codecs,
    ['hevc', 'eac3']
  );
  const error = byId(checks, 'last-error');
  assert.equal(
    error.finding.kind === 'failure' && error.finding.cause,
    'codec'
  );
});

test('a converted file is not a decoder problem', () => {
  const checks = diagnose(input({ last: failure({ converted: true }) }));
  assert.equal(byId(checks, 'decoders').state, 'ok');
  const error = byId(checks, 'last-error');
  assert.equal(
    error.finding.kind === 'failure' && error.finding.cause,
    'version'
  );
});

test('the cause follows a failing server, then a slow connection', () => {
  const last = failure({ video: 'h264', audio: 'aac', stage: 'playback' });
  const down = byId(
    diagnose(input({ last, server: { kind: 'no-answer' } })),
    'last-error'
  );
  assert.equal(down.finding.kind === 'failure' && down.finding.cause, 'server');
  const slow = byId(
    diagnose(input({ last, speed: { kind: 'measured', mbps: 6 } })),
    'last-error'
  );
  assert.equal(
    slow.finding.kind === 'failure' && slow.finding.cause,
    'connection'
  );
  // Before anything played, a slow line alone doesn't explain it.
  const start = byId(
    diagnose(
      input({
        last: { ...last, stage: 'start' },
        speed: { kind: 'measured', mbps: 6 },
      })
    ),
    'last-error'
  );
  assert.equal(
    start.finding.kind === 'failure' && start.finding.cause,
    'version'
  );
});

test('an old failure is history', () => {
  const error = byId(
    diagnose(input({ last: failure({ at: NOW - OLD_FAILURE_MS - 1 }) })),
    'last-error'
  );
  assert.equal(error.state, 'ok');
  assert.equal(error.finding.kind === 'failure' && error.finding.old, true);
});

test('the connection against the quality cap', () => {
  const fits = byId(
    diagnose(
      input({ capBps: 8_000_000, speed: { kind: 'measured', mbps: 12 } })
    ),
    'connection'
  );
  assert.equal(fits.state, 'ok');
  const below = byId(
    diagnose(
      input({ capBps: 20_000_000, speed: { kind: 'measured', mbps: 12 } })
    ),
    'connection'
  );
  assert.equal(below.state, 'warn');
  assert.deepEqual(below.finding, {
    kind: 'speed-below-cap',
    mbps: 12,
    capBps: 20_000_000,
    suggest: 8_000_000,
  });
  const original = byId(
    diagnose(input({ speed: { kind: 'measured', mbps: 9 } })),
    'connection'
  );
  assert.deepEqual(original.finding, {
    kind: 'speed-low',
    mbps: 9,
    suggest: 4_000_000,
  });
  const unusable = byId(
    diagnose(input({ speed: { kind: 'measured', mbps: 1 } })),
    'connection'
  );
  assert.equal(unusable.state, 'fail');
  const noConvert = byId(
    diagnose(
      input({ canConvert: false, speed: { kind: 'measured', mbps: 9 } })
    ),
    'connection'
  );
  assert.equal(
    noConvert.finding.kind === 'speed-low' && noConvert.finding.suggest,
    0
  );
  assert.equal(
    byId(
      diagnose(input({ speed: { kind: 'failed' }, saveData: true })),
      'connection'
    ).finding.kind,
    'speed-unmeasured'
  );
});

test('a cap fits with room to spare', () => {
  assert.equal(capFor(100, CAPS), 20_000_000);
  assert.equal(capFor(10, CAPS), 8_000_000);
  assert.equal(capFor(6, CAPS), 4_000_000);
  assert.equal(capFor(1, CAPS), 0);
});
