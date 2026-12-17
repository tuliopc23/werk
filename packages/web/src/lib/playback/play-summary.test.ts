import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { SourceInfo } from '@/lib/jellyfin/types';
import { timeLeftMs, versionAudio, versionPicture } from './play-summary';

const addon = (extra: Partial<NonNullable<SourceInfo['aiostreams']>>) =>
  ({
    aiostreams: {
      name: '',
      description: '',
      addon: '',
      type: 'debrid',
      visualTags: [],
      audioTags: [],
      audioChannels: [],
      languages: [],
      ...extra,
    },
  }) as SourceInfo;

test('time left counts only what is worth saying', () => {
  assert.equal(timeLeftMs(0, 3_600_000), 0);
  assert.equal(timeLeftMs(600_000, 0), 0);
  assert.equal(timeLeftMs(1_800_000, 3_600_000), 1_800_000);
  assert.equal(timeLeftMs(3_570_000, 3_600_000), 0);
  assert.equal(timeLeftMs(3_700_000, 3_600_000), 0);
});

test('the picture comes from the addon, else the file', () => {
  assert.equal(
    versionPicture(addon({ resolution: '2160p', visualTags: ['DV', 'HDR10'] })),
    '4K Dolby Vision'
  );
  assert.equal(
    versionPicture(addon({ resolution: '1080p', visualTags: ['HDR10+'] })),
    '1080p HDR'
  );
  assert.equal(versionPicture(addon({ resolution: '720p' })), '720p');
  assert.equal(
    versionPicture({
      MediaStreams: [{ Type: 'Video', Height: 1080, VideoRange: 'SDR' }],
    } as SourceInfo),
    '1080p'
  );
  assert.equal(versionPicture({} as SourceInfo), undefined);
});

test('the sound is the first of the user languages the version has', () => {
  const file = {
    DefaultAudioStreamIndex: 1,
    MediaStreams: [
      { Type: 'Audio', Index: 1, Language: 'jpn' },
      { Type: 'Audio', Index: 2, Language: 'eng' },
    ],
  } as SourceInfo;
  assert.equal(versionAudio(file, ['eng']), 'eng');
  assert.equal(versionAudio(file, ['fre']), 'jpn');
  assert.equal(
    versionAudio(addon({ languages: ['Italian', 'English'] }), ['eng']),
    'English'
  );
  assert.equal(
    versionAudio(addon({ languages: ['Italian', 'English'] }), []),
    'Italian'
  );
  assert.equal(
    versionAudio(addon({ languages: ['Unknown'] }), ['eng']),
    undefined
  );
});
