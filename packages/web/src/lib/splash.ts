import React from 'react';

/** Outlasts index.html's exit animations. */
const EXIT_MS = 750;

/** The start motion and its chime, from the moment both begin, to read as a whole. */
const BRAND_MS = 3400;

declare global {
  interface Window {
    __werkSplashStart?: number;
  }
}

export function endSplash(): void {
  const splash = document.getElementById('splash');
  if (!splash || splash.dataset.ending !== undefined) return;
  const wait =
    window.matchMedia('(prefers-reduced-motion: reduce)').matches ||
    document.documentElement.dataset.perf === 'lite'
      ? 0
      : BRAND_MS - (performance.now() - (window.__werkSplashStart ?? 0));
  if (wait > 0) {
    setTimeout(endSplash, wait);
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
