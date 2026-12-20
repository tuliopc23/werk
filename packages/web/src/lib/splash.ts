import React from 'react';
import { lowPerf } from '@/lib/perf/tier';

/** Outlasts index.html's exit animations. */
const EXIT_MS = 750;
const FILL_LIMIT_MS = 4000;
const CHECK_MS = 100;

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

function onScreen(element: Element): boolean {
  const r = element.getBoundingClientRect();
  return (
    r.width > 0 &&
    r.bottom > 0 &&
    r.top < innerHeight &&
    r.right > 0 &&
    r.left < innerWidth
  );
}

function loadingOnScreen(): boolean {
  for (const skeleton of document.querySelectorAll('.UI-Skeleton__root'))
    if (onScreen(skeleton)) return true;
  for (const image of document.querySelectorAll('img'))
    if (!image.complete && onScreen(image)) return true;
  return false;
}

function endWhenFilled(rendered: () => boolean): void {
  // Legacy TVs: out on the first rendered route, with no layout reads polling.
  if (__LEGACY_TV__) {
    const checkLegacy = () => {
      if (rendered()) endSplash();
      else setTimeout(checkLegacy, CHECK_MS);
    };
    checkLegacy();
    setTimeout(endSplash, FILL_LIMIT_MS);
    return;
  }
  const limit = performance.now() + FILL_LIMIT_MS;
  setTimeout(endSplash, FILL_LIMIT_MS);
  const check = () => {
    if (performance.now() >= limit) return;
    if (!rendered() || loadingOnScreen())
      return void setTimeout(check, CHECK_MS);
    // Loaded pictures can still be decoding.
    const shown = [...document.querySelectorAll('img')].filter(onScreen);
    void Promise.all(
      shown.map((image) => image.decode().catch(() => undefined))
    ).then(endSplash);
  };
  check();
}

/** `rendered` holds the splash until it passes and nothing on screen is still loading. */
export function SplashEnd({ rendered }: { rendered?: () => boolean }): null {
  React.useEffect(() => {
    if (rendered) endWhenFilled(rendered);
    else endSplash();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return null;
}
