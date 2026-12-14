import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isReplay } from './replay';

test('sports recordings and videos are replays, channels and other items are not', () => {
  assert.ok(isReplay({ Type: 'Recording', IsSports: true }));
  assert.ok(isReplay({ Type: 'Movie', Genres: ['Documentary', ' Sport '] }));
  assert.ok(isReplay({ Type: 'Episode', Genres: ['Sports'] }));
  assert.ok(!isReplay({ Type: 'TvChannel', IsSports: true }));
  assert.ok(!isReplay({ Type: 'Program', IsSports: true, IsLive: true }));
  assert.ok(!isReplay({ Type: 'Movie', Genres: ['Sports drama'] }));
  assert.ok(!isReplay({ Type: 'Episode' }));
  assert.ok(!isReplay(undefined));
});
