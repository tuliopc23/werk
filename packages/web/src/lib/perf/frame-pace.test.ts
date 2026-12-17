import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  FRAME_PACE_POLICY,
  type FramePacePolicy,
  createFramePaceMonitor,
  median,
} from './frame-pace.js';

/** A clock and a frame queue the test drives by hand. */
type PolicyOverrides = Partial<FramePacePolicy>;

function rig(overrides: PolicyOverrides = {}) {
  let time = 0;
  const queue: Array<() => void> = [];
  const slow: number[] = [];
  let steady = 0;
  const monitor = createFramePaceMonitor({
    onSlow: (lostMs) => slow.push(lostMs),
    onSteady: () => steady++,
    now: () => time,
    requestFrame: (callback) => queue.push(callback),
    policy: { ...FRAME_PACE_POLICY, warmupMs: 0, ...overrides },
  });
  /** One key press, then a frame every `gap` milliseconds until the window closes. */
  function press(gap: number, frames = 40) {
    monitor.noteKey();
    for (let i = 0; i < frames; i++) {
      time += gap;
      const next = queue.shift();
      if (!next) return;
      next();
    }
  }
  return {
    monitor,
    press,
    queued: () => queue.length,
    slow,
    steady: () => steady,
    advance: (ms: number) => (time += ms),
  };
}

describe('median', () => {
  it('takes the middle value, and zero for nothing', () => {
    assert.equal(median([3, 1, 2]), 2);
    assert.equal(median([4, 1, 3, 2]), 3);
    assert.equal(median([]), 0);
  });
});

describe('createFramePaceMonitor', () => {
  it('reports a slow TV once, after the median of twelve presses', () => {
    const r = rig();
    // 40 ms frames lose about 23 ms each, so a window loses well over the limit.
    for (let i = 0; i < 11; i++) {
      r.press(40);
      r.advance(1000);
    }
    assert.equal(r.slow.length, 0);
    r.press(40);
    assert.equal(r.slow.length, 1);
    assert.ok(r.slow[0] > FRAME_PACE_POLICY.slowLostMs);
    r.advance(1000);
    r.press(40);
    assert.equal(r.slow.length, 1, 'stops measuring after the verdict');
  });

  it('holds a steady TV and reports it steady after its first calm verdict', () => {
    const r = rig();
    for (let i = 0; i < 11; i++) {
      r.press(16.7);
      r.advance(1000);
    }
    assert.equal(r.steady(), 0);
    r.press(16.7);
    assert.equal(r.steady(), 1);
    assert.equal(r.slow.length, 0);
    r.advance(1000);
    r.press(16.7);
    assert.equal(r.steady(), 1, 'reports steady once');
  });

  it('does not bill a commit stall as lost time', () => {
    const r = rig();
    // The first frame arrives after a stall longer than the limit: no window.
    for (let i = 0; i < 12; i++) {
      r.press(FRAME_PACE_POLICY.maxFrameIntervalMs + 50);
      r.advance(1000);
    }
    assert.equal(r.slow.length, 0);
    assert.equal(r.steady(), 0);
  });

  it('measures nothing during warm-up', () => {
    const r = rig({ warmupMs: 20_000 });
    r.monitor.noteKey();
    assert.equal(r.queued(), 0);
    r.advance(20_000);
    r.monitor.noteKey();
    assert.equal(r.queued(), 1);
  });

  it('measures nothing while sampling is not allowed', () => {
    let allowed = false;
    const queue: Array<() => void> = [];
    const monitor = createFramePaceMonitor({
      onSlow: () => {},
      shouldSample: () => allowed,
      now: () => 0,
      requestFrame: (callback) => queue.push(callback),
      policy: { ...FRAME_PACE_POLICY, warmupMs: 0 },
    });
    monitor.noteKey();
    assert.equal(queue.length, 0);
    allowed = true;
    monitor.noteKey();
    assert.equal(queue.length, 1);
  });

  it('stops for good when told to', () => {
    const r = rig();
    r.monitor.stop();
    for (let i = 0; i < 12; i++) {
      r.press(40);
      r.advance(1000);
    }
    assert.equal(r.slow.length, 0);
  });
});
