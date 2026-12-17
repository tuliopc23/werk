import React from 'react';
import { lowPerf } from '@/lib/perf/tier';

/** Outlasts index.html's exit animations. */
const EXIT_MS = 750;

/** The start motion and its chime, from the moment both begin, to read as a whole. */
const BRAND_MS = 3400;

let timer: ReturnType<typeof setTimeout> | undefined;

declare global {
  interface Window {
    __werkSplashStart?: number;
  }
}

export function endSplash(): void {
  const splash = document.getElementById('splash');
  if (!splash || splash.dataset.ending !== undefined) return;
  const html = document.documentElement;
  const wait =
    window.matchMedia('(prefers-reduced-motion: reduce)').matches ||
    lowPerf() ||
    // Seen already today: only as long as the app takes.
    html.hasAttribute('data-sp-brief')
      ? 0
      : BRAND_MS - (performance.now() - (window.__werkSplashStart ?? 0));
  clearTimeout(timer);
  if (wait > 0) {
    timer = setTimeout(endSplash, wait);
    // A key or a tap, from index.html, brings the end forward.
    window.addEventListener('werk-splash-skip', endSplash, { once: true });
    return;
  }
  splash.dataset.ending = '';
  const root = document.getElementById('root');
  if (root) root.dataset.arriving = '';
  setTimeout(() => {
    splash.remove();
    if (root) delete root.dataset.arriving;
  }, EXIT_MS);
}

export function SplashEnd(): null {
  React.useEffect(endSplash, []);
  return null;
}
