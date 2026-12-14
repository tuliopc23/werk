// What a page with a video on it needs, apart from the player itself.
import React from 'react';
import type { VideoFit } from '@/lib/settings';

export function usePlayerPage(enabled = true) {
  React.useLayoutEffect(() => {
    if (!enabled) return;
    const html = document.documentElement;
    const previous = [html.style.overflowY, html.style.scrollbarGutter];
    html.style.overflowY = 'hidden';
    html.style.scrollbarGutter = 'auto';
    html.classList.add('playing');
    return () => {
      [html.style.overflowY, html.style.scrollbarGutter] = previous;
      html.classList.remove('playing');
    };
  }, [enabled]);
}

export const OBJECT_FIT: Record<VideoFit, string> = {
  fit: 'object-contain',
  crop: 'object-cover',
  stretch: 'object-fill',
};
