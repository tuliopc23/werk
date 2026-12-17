import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  FeedFailover,
  feedGroup,
  mainFeed,
  nextFeed,
  setFeedGroups,
  STALL_MS,
  type Timers,
} from './failover';

/** A clock moved by hand. */
function fakeTimers() {
  let now = 0;
  let id = 0;
  const pending = new Map<number, { at: number; run: () => void }>();
  const timers: Timers = {
    set(run, ms) {
      pending.set(++id, { at: now + ms, run });
      return id;
    },
    clear(handle) {
      pending.delete(handle as number);
    },
  };
  const advance = (ms: number) => {
    now += ms;
    for (const [key, timer] of [...pending].sort((a, b) => a[1].at - b[1].at))
      if (timer.at <= now && pending.delete(key)) timer.run();
  };
  return { timers, advance, pending: () => pending.size };
}

const GROUP = ['a', 'b', 'c'];
const groupOf = (id: string) => (GROUP.includes(id) ? GROUP : undefined);

function setup() {
  const clock = fakeTimers();
  const switches: string[] = [];
  const failover: FeedFailover = new FeedFailover(
    (to) => {
      switches.push(to);
      // The player opens the next feed, as it does on a switch.
      failover.play(to);
    },
    groupOf,
    STALL_MS,
    clock.timers
  );
  return { clock, switches, failover };
}

test('a feed with no picture after the stall time hands on, not before', () => {
  const { clock, switches, failover } = setup();
  failover.play('a');
  clock.advance(STALL_MS - 1);
  assert.deepEqual(switches, []);
  clock.advance(1);
  assert.deepEqual(switches, ['b']);
  // The next feed gets its own full wait.
  clock.advance(STALL_MS - 1);
  assert.deepEqual(switches, ['b']);
  clock.advance(1);
  assert.deepEqual(switches, ['b', 'c']);
});

test('a feed that shows a picture is left playing', () => {
  const { clock, switches, failover } = setup();
  failover.play('a');
  clock.advance(5_000);
  failover.start();
  clock.advance(STALL_MS * 4);
  assert.deepEqual(switches, []);
  assert.equal(clock.pending(), 0);
});

test('a failure while playing switches at once, and each feed is tried once', () => {
  const { clock, switches, failover } = setup();
  failover.play('b');
  failover.start();
  failover.fail();
  assert.deepEqual(switches, ['c']);
  failover.start();
  failover.fail();
  // Wraps round to the feed before the first.
  assert.deepEqual(switches, ['c', 'a']);
  failover.fail();
  // Every feed has failed, so it stops on the last one.
  assert.deepEqual(switches, ['c', 'a']);
  clock.advance(STALL_MS * 2);
  assert.deepEqual(switches, ['c', 'a']);
});

test('picking a feed by hand starts a new run', () => {
  const { switches, failover } = setup();
  failover.play('a');
  failover.fail();
  failover.fail();
  assert.deepEqual(switches, ['b', 'c']);
  failover.play('a');
  failover.fail();
  assert.deepEqual(switches, ['b', 'c', 'b']);
});

test('a channel without backups is never switched or timed', () => {
  const { clock, switches, failover } = setup();
  failover.play('solo');
  assert.equal(clock.pending(), 0);
  failover.fail();
  clock.advance(STALL_MS * 2);
  assert.deepEqual(switches, []);
});

test('a stale failure of an earlier feed is ignored', () => {
  const { switches, failover } = setup();
  failover.play('a');
  failover.play('solo');
  failover.fail('a');
  assert.deepEqual(switches, []);
});

test('groups by source, a match before the lineup', () => {
  setFeedGroups('lineup', [['x', 'y'], ['lonely']]);
  assert.deepEqual(feedGroup('y'), ['x', 'y']);
  assert.equal(feedGroup('lonely'), undefined);
  assert.equal(mainFeed('y'), 'x');
  setFeedGroups('match', [['y', 'z']]);
  assert.deepEqual(feedGroup('y'), ['y', 'z']);
  setFeedGroups('match', []);
  setFeedGroups('lineup', []);
  assert.equal(mainFeed('y'), 'y');
  assert.equal(nextFeed(['p', 'q'], 'q', new Set(['q'])), 'p');
});
