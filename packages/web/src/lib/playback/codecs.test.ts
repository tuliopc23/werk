import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  CONVERTED_AUDIO,
  defaultAudioCodec,
  defaultAudioOrdinal,
  directFirst,
  TV_AUDIO,
} from './codecs.js';
import type { SourceInfo } from '@/lib/jellyfin/types';

function version(
  name: string,
  streams: Array<Partial<Record<string, unknown>>>,
  index?: number
): SourceInfo {
  return {
    Name: name,
    MediaStreams: streams,
    DefaultAudioStreamIndex: index,
  } as unknown as SourceInfo;
}

describe('defaultAudioCodec', () => {
  it('reads the codec of the default audio track', () => {
    const source = version(
      'a',
      [
        { Type: 'Video', Index: 0, Codec: 'h264' },
        { Type: 'Audio', Index: 1, Codec: 'AAC' },
        { Type: 'Audio', Index: 2, Codec: 'dts' },
      ],
      2
    );
    assert.equal(defaultAudioCodec(source), 'dts');
  });

  it('falls back to the first audio track when the default is not named', () => {
    const source = version('a', [{ Type: 'Audio', Index: 4, Codec: 'eac3' }]);
    assert.equal(defaultAudioCodec(source), 'eac3');
  });

  it('is nothing for a version with no audio', () => {
    assert.equal(
      defaultAudioCodec(version('a', [{ Type: 'Video', Codec: 'h264' }])),
      undefined
    );
  });
});

describe('directFirst', () => {
  it('moves the versions the player takes to the front, keeping each group in order', () => {
    const order = directFirst(
      ['dts-1', 'aac-1', 'truehd-1', 'ac3-1', 'aac-2'],
      (name) => !name.startsWith('dts') && !name.startsWith('truehd')
    );
    assert.deepEqual(order, ['aac-1', 'ac3-1', 'aac-2', 'dts-1', 'truehd-1']);
  });

  it('keeps the order when everything is taken', () => {
    assert.deepEqual(
      directFirst([3, 1, 2], () => true),
      [3, 1, 2]
    );
  });

  it('is empty for nothing', () => {
    assert.deepEqual(
      directFirst([], () => true),
      []
    );
  });
});

describe('TV_AUDIO', () => {
  it('lists what the TV decodes itself, lowercase', () => {
    assert.deepEqual([...TV_AUDIO], ['aac', 'mp3', 'ac3', 'eac3']);
  });
});

describe('CONVERTED_AUDIO', () => {
  it('lists the codecs the service converts to AC-3', () => {
    assert.deepEqual([...CONVERTED_AUDIO], ['dts', 'truehd']);
  });
});

describe('defaultAudioOrdinal', () => {
  it('counts the default track among the audio tracks alone', () => {
    const source = version(
      'a',
      [
        { Type: 'Video', Index: 0, Codec: 'h264' },
        { Type: 'Subtitle', Index: 1, Codec: 'subrip' },
        { Type: 'Audio', Index: 2, Codec: 'aac' },
        { Type: 'Audio', Index: 3, Codec: 'dts' },
      ],
      3
    );
    assert.equal(defaultAudioOrdinal(source), 1);
  });

  it('is the first audio track when the default is not named', () => {
    const source = version('a', [
      { Type: 'Video', Index: 0, Codec: 'h264' },
      { Type: 'Audio', Index: 5, Codec: 'truehd' },
    ]);
    assert.equal(defaultAudioOrdinal(source), 0);
  });

  it('is nothing for a version with no audio', () => {
    assert.equal(
      defaultAudioOrdinal(version('a', [{ Type: 'Video', Index: 0 }])),
      null
    );
  });
});
