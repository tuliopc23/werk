import assert from 'node:assert/strict';
import test from 'node:test';
import {
  channelMonogram,
  channelToneOf,
  epgToneOf,
  splitChannelMeta,
} from './epg-theme';

test('splitChannelMeta extracts region and deduplicated quality badges', () => {
  const meta = splitChannelMeta('UK: SKY SPORT MAIN EVENT RAW FHD raw');
  assert.equal(meta.region, 'UK');
  assert.equal(meta.name, 'SKY SPORT MAIN EVENT');
  assert.deepEqual(meta.badges, ['RAW', 'FHD']);
});

test('splitChannelMeta handles plain channel names cleanly', () => {
  const meta = splitChannelMeta('Arte');
  assert.equal(meta.region, undefined);
  assert.equal(meta.name, 'Arte');
  assert.deepEqual(meta.badges, []);
});

test('channelMonogram builds crisp short monograms', () => {
  assert.equal(channelMonogram('UK: SKY SPORT F1 RAW'), 'SSF');
  assert.equal(channelMonogram('TF1 HD'), 'TF1');
  assert.equal(channelMonogram(''), 'TV');
});

test('epgToneOf groups matching genres and falls back deterministically', () => {
  assert.equal(
    epgToneOf({ Name: 'Champions League Live' }, { Name: 'Channel 1' }),
    0
  );
  assert.equal(epgToneOf({ Name: 'Evening News' }, { Name: 'Channel 2' }), 1);
  assert.equal(epgToneOf({ Name: 'Die Hard 2', Genres: ['Movies'] }), 2);
  const a = channelToneOf({ Name: 'Mystery Channel' });
  const b = channelToneOf({ Name: 'Mystery Channel' });
  assert.equal(a, b);
  assert.ok(a >= 0 && a <= 9);
});
