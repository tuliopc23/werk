/**
 * Frame pace after key presses: how much of each animation frame a TV loses
 * once someone presses a key. Adapted from Nuvio TV Smart's
 * js/platform/tvAdaptiveTier.js (GPL-3.0), keeping its single-window path,
 * which is the one its default policy takes.
 *
 * The model year says which engine a TV has, not how fast its board is, so
 * this measures what the TV delivers. It only reports; tier.ts decides what a
 * slow report means.
 */

export interface FramePacePolicy {
  /** Time after a key press in which late frames are counted. */
  windowMs: number;
  /** Key presses per verdict: the median over this many windows. */
  sampleKeys: number;
  frameMs: number;
  /** A frame interval longer than this counts as lost time. */
  lateFrameMs: number;
  /** A longer gap is a commit or decode stall, not steady pacing: drop the window. */
  maxFrameIntervalMs: number;
  /** Samples older than this do not chain into a verdict. */
  sampleMaxAgeMs: number;
  /**
   * Measured with every effect on: a 2025 OLED loses about 33 ms of each
   * window, a 2019 entry-level set 75 to 120 ms. The limit sits between.
   */
  slowLostMs: number;
  /** Startup renders and first-run network work are not the steady state. */
  warmupMs: number;
}

export const FRAME_PACE_POLICY: Readonly<FramePacePolicy> = Object.freeze({
  windowMs: 350,
  sampleKeys: 12,
  frameMs: 16.7,
  lateFrameMs: 25,
  maxFrameIntervalMs: 250,
  sampleMaxAgeMs: 30_000,
  slowLostMs: 60,
  warmupMs: 20_000,
});

export function median(values: readonly number[]): number {
  const sorted = values.slice().sort((a, b) => a - b);
  return sorted.length ? sorted[Math.floor(sorted.length / 2)] : 0;
}

export interface FramePaceOptions {
  /** Called once, with the median lost milliseconds, when the TV is slow. */
  onSlow: (lostMs: number) => void;
  /** Called once when a window holds its frame rate. */
  onSteady?: () => void;
  /** Whether a key press should be measured right now. */
  shouldSample?: () => boolean;
  policy?: FramePacePolicy;
  now?: () => number;
  requestFrame?: (callback: () => void) => void;
}

export interface FramePace {
  /** Call on every key press; presses during an open window are covered by it. */
  noteKey(): void;
  /** Stops measuring for good. */
  stop(): void;
}

export function createFramePaceMonitor({
  onSlow,
  onSteady,
  shouldSample,
  policy = FRAME_PACE_POLICY,
  now = () => globalThis.performance.now(),
  requestFrame = (callback) =>
    globalThis.requestAnimationFrame(() => callback()),
}: FramePaceOptions): FramePace {
  const startedAt = now();
  const samples: number[] = [];
  const sampleTimes: number[] = [];
  let sampling = false;
  let reported = false;
  let steady = false;

  const pruneOld = (at: number) => {
    while (sampleTimes.length && at - sampleTimes[0] > policy.sampleMaxAgeMs) {
      samples.shift();
      sampleTimes.shift();
    }
  };

  const judge = (at: number, lostMs: number) => {
    pruneOld(at);
    samples.push(lostMs);
    sampleTimes.push(at);
    if (samples.length > policy.sampleKeys) {
      samples.shift();
      sampleTimes.shift();
    }
    if (samples.length < policy.sampleKeys) return;
    const typical = median(samples);
    if (typical > policy.slowLostMs) {
      reported = true;
      onSlow(typical);
      return;
    }
    if (!steady) {
      steady = true;
      onSteady?.();
    }
  };

  const allowed = () => (shouldSample ? shouldSample() : true);

  return {
    noteKey() {
      if (reported || sampling || now() - startedAt < policy.warmupMs) return;
      if (!allowed()) return;
      sampling = true;
      const keyAt = now();
      let lastFrameAt: number | null = null;
      let lostMs = 0;

      const onFrame = () => {
        const frameAt = now();
        if (globalThis.document?.hidden) {
          sampling = false;
          return;
        }
        if (lastFrameAt === null) {
          // Anchor to the first frame so dispatch and the vsync wait are not billed.
          if (frameAt - keyAt > policy.maxFrameIntervalMs) {
            sampling = false;
            return;
          }
          lastFrameAt = frameAt;
        } else {
          const interval = frameAt - lastFrameAt;
          lastFrameAt = frameAt;
          if (interval > policy.maxFrameIntervalMs) {
            sampling = false;
            return;
          }
          if (interval > policy.lateFrameMs)
            lostMs += interval - policy.frameMs;
        }
        if (frameAt - keyAt < policy.windowMs) {
          requestFrame(onFrame);
          return;
        }
        sampling = false;
        if (!allowed() || reported) return;
        judge(frameAt, lostMs);
      };

      requestFrame(onFrame);
    },
    stop() {
      reported = true;
    },
  };
}
