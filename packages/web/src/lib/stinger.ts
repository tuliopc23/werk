/** Werk's short signature (the chime's first beat and the start of its swell), once a session. */
let played = false;

export function playStinger(): void {
  if (played || document.visibilityState !== 'visible') return;
  try {
    if (
      localStorage.getItem('werk-sound') === 'off' ||
      window.matchMedia('(prefers-reduced-motion: reduce)').matches
    )
      return;
    played = true;
    const audio = new Audio(
      new URL('./werk-stinger.mp3', document.baseURI).href
    );
    audio.volume = 0.7;
    void audio.play().catch(() => {});
  } catch {
    // Sound is a nicety; never let it break playback.
  }
}
