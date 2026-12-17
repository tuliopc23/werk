import { createLive, useLive } from '@/lib/live-value';
import { itemTitle } from '@/lib/format';
import type { BaseItemDto, SourceInfo } from '@/lib/jellyfin/types';
import { storage } from '@/lib/storage';
import type { LastFailure } from './diagnose';
import { transcodes } from './transcoding';

const KEY = 'werk-last-failure';

/** The last time a video didn't play on this device, which "Why won't it play" reads. */
const last = createLive<LastFailure | null>(storage.get<LastFailure>(KEY));

export const lastFailure = (): LastFailure | null => last.get();
export const useLastFailure = (): LastFailure | null => useLive(last);

/** Keeps a failure, with the file's own format where there was a version to open. */
export function noteFailure({
  message,
  item,
  source,
  stage,
}: {
  message: string;
  item?: BaseItemDto | null;
  source?: SourceInfo | null;
  stage: LastFailure['stage'];
}): void {
  const streams = source?.MediaStreams ?? [];
  const stream = (type: 'Video' | 'Audio', index?: number | null) =>
    (
      streams.find((s) => s.Type === type && s.Index === index) ??
      streams.find((s) => s.Type === type)
    )?.Codec ?? undefined;
  const failure: LastFailure = {
    message,
    at: Date.now(),
    title: item ? itemTitle(item) : '',
    stage,
    container: source?.Container ?? undefined,
    video: stream('Video'),
    audio: stream('Audio', source?.DefaultAudioStreamIndex),
    converted: !!source && transcodes(source),
  };
  storage.set(KEY, failure);
  last.set(failure);
}

export function forgetFailure(): void {
  storage.remove(KEY);
  last.set(null);
}
