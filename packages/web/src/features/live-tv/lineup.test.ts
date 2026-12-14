import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { arrangeLineup, channelKey, feedGroupsOf, hasNumber } from './lineup';

const channel = (
  Id: string,
  Name: string,
  extra: Partial<BaseItemDto> = {}
): BaseItemDto => ({ Id, Name, Type: 'TvChannel', ...extra });

test('feeds of one channel share a key, other channels do not', () => {
  assert.equal(
    channelKey('ESPN HD [BR]'),
    channelKey('ESPN FHD (Backup) [BR]')
  );
  assert.equal(channelKey('Sport TV 1 1080p'), channelKey('SPORT TV 1 HEVC'));
  assert.equal(channelKey('Globo  4K'), 'globo');
  assert.notEqual(channelKey('ESPN [US]'), channelKey('ESPN [BR]'));
  assert.notEqual(channelKey('Sky Sports +1'), channelKey('Sky Sports'));
  assert.notEqual(channelKey('ESPN 2'), channelKey('ESPN'));
  assert.equal(channelKey('Télé Québec'), 'tele quebec');
});

test('duplicates are shown once, with the rest as backups in order', () => {
  const lineup = arrangeLineup(
    [
      channel('1', 'ESPN HD', { ChannelNumber: '10' }),
      channel('2', 'Globo'),
      channel('3', 'ESPN FHD', { ChannelNumber: '310' }),
      channel('4', 'ESPN (backup)'),
    ],
    { merge: true }
  );
  assert.deepEqual(
    lineup.channels.map((c) => c.Id),
    ['1', '2']
  );
  assert.deepEqual(feedGroupsOf(lineup), [['1', '3', '4']]);
  assert.equal(lineup.merged, 2);
  assert.ok(hasNumber(lineup, lineup.channels[0], '310'));
  assert.ok(!hasNumber(lineup, lineup.channels[1], '310'));
});

test('favourites come first, and a favourite feed is the one shown', () => {
  const fav = channel('3', 'ESPN FHD', {
    UserData: { IsFavorite: true, Key: '' },
  });
  const lineup = arrangeLineup(
    [channel('1', 'ESPN HD'), channel('2', 'Globo'), fav],
    { favourites: [fav], merge: true }
  );
  assert.deepEqual(
    lineup.channels.map((c) => c.Id),
    ['3', '2']
  );
  assert.deepEqual(feedGroupsOf(lineup), [['3', '1']]);
});

test('without merging, only favourites move', () => {
  const fav = channel('2', 'Globo', {
    UserData: { IsFavorite: true, Key: '' },
  });
  const lineup = arrangeLineup(
    [channel('1', 'ESPN HD'), fav, channel('3', 'ESPN FHD')],
    { favourites: [fav], merge: false }
  );
  assert.deepEqual(
    lineup.channels.map((c) => c.Id),
    ['2', '1', '3']
  );
  assert.equal(lineup.backups.size, 0);
});

test('a channel without a name is never merged', () => {
  const lineup = arrangeLineup([channel('1', ''), channel('2', '')], {
    merge: true,
  });
  assert.equal(lineup.channels.length, 2);
});
