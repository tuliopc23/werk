import React from 'react';

/** Outlasts index.html's exit animations. */
const EXIT_MS = 750;

/** Werk's start motion needs this long, from navigation, to read as a whole. */
const BRAND_MS = 2200;

export function endSplash(): void {
  const splash = document.getElementById('splash');
  if (!splash || splash.dataset.ending !== undefined) return;
  const wait = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    ? 0
    : BRAND_MS - performance.now();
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
