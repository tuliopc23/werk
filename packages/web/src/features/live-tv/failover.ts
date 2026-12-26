/**
 * Backup feeds: channels that carry the same thing, such as one channel listed
 * by several sources, or every channel showing one match. A feed that fails,
 * or shows no picture in time, hands on to the next one in its group, each
 * tried once.
 */

/** How long a feed may take to show a picture before the next one is tried. */
export const STALL_MS = 15_000;

/** Where the groups came from: the live page's lineup, or a match's channels. */
export type FeedSource = 'lineup' | 'match';

const groups: Record<FeedSource, Map<string, readonly string[]>> = {
  lineup: new Map(),
  match: new Map(),
};

/** Replaces one source's groups; each group lists its feeds best first. */
export function setFeedGroups(
  source: FeedSource,
  list: readonly (readonly string[])[]
): void {
  const byId = new Map<string, readonly string[]>();
  for (const group of list)
    if (group.length > 1) for (const id of group) byId.set(id, group);
  groups[source] = byId;
}

/** A channel outside the match's group was played: the match is over. */
export function leaveMatchUnless(id: string): void {
  if (groups.match.size && !groups.match.has(id)) groups.match = new Map();
}

/** The feeds carrying the same as this one, best first; a match's come first. */
export const feedGroup = (id: string): readonly string[] | undefined =>
  groups.match.get(id) ?? groups.lineup.get(id);

/** The channel a backup stands in for, so it counts as that channel. */
export const mainFeed = (id: string): string => feedGroup(id)?.[0] ?? id;

/**
 * The feed to try after `failed`: the next one in its group not tried yet,
 * wrapping round to those before it.
 */
export function nextFeed(
  group: readonly string[],
  failed: string,
  tried: ReadonlySet<string>
): string | undefined {
  const at = group.indexOf(failed);
  const order = [...group.slice(at + 1), ...group.slice(0, Math.max(0, at))];
  return order.find((id) => id !== failed && !tried.has(id));
}

export interface Timers {
  set(run: () => void, ms: number): unknown;
  clear(handle: unknown): void;
}

const windowTimers: Timers = {
  set: (run, ms) => setTimeout(run, ms),
  clear: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/**
 * Watches the feed playing: a failure, or no picture within `stallMs`,
 * switches to the next feed in its group. A feed picked by hand starts over,
 * with every feed of its group to try again.
 */
export class FeedFailover {
  private playing: string | null = null;
  private started = false;
  private timer: unknown = null;
  /** Feeds of the current run that failed, or were switched to. */
  private tried = new Set<string>();
  /** The feed this switched to, which is the next to play. */
  private switchedTo: string | null = null;

  constructor(
    private readonly onSwitch: (to: string, from: string) => boolean | void,
    private readonly groupOf: (
      id: string
    ) => readonly string[] | undefined = feedGroup,
    private readonly stallMs = STALL_MS,
    private readonly timers: Timers = windowTimers
  ) {}

  /** Marks a deferred/offered switch as accepted so the new feed inherits `tried`. */
  commitSwitch(to: string): void {
    this.switchedTo = to;
  }

  /** A feed began playing, by hand or by a switch. */
  play(id: string): void {
    if (id === this.playing) return;
    this.stopTimer();
    if (id !== this.switchedTo) this.tried = new Set();
    this.switchedTo = null;
    this.playing = id;
    this.started = false;
    this.tried.add(id);
    if (this.groupOf(id))
      this.timer = this.timers.set(() => this.fail(id), this.stallMs);
  }

  /** It shows a picture. */
  start(): void {
    this.started = true;
    this.stopTimer();
  }

  /** It failed while playing or before it started. */
  fail(id = this.playing): void {
    if (!id || id !== this.playing || this.switchedTo) return;
    this.stopTimer();
    const group = this.groupOf(id);
    const next = group && nextFeed(group, id, this.tried);
    if (!next) return;
    this.tried.add(next);
    this.switchedTo = next;
    const result = this.onSwitch(next, id);
    if (result === false) this.switchedTo = null;
  }

  /**
   * Nothing plays any more. A switch under way is kept, with the feeds its
   * run has tried: the player closes and opens again for the next feed, and
   * that feed must not start the run over.
   */
  stop(): void {
    this.stopTimer();
    this.playing = null;
  }

  /** Forgets the run, as when the player is left. */
  reset(): void {
    this.stop();
    this.switchedTo = null;
    this.tried = new Set();
  }

  get waitingForPicture(): boolean {
    return !!this.playing && !this.started && this.timer !== null;
  }

  private stopTimer(): void {
    if (this.timer !== null) this.timers.clear(this.timer);
    this.timer = null;
  }
}
