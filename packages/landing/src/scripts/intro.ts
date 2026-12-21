const SESSION_KEY = 'werk-landing-intro-seen';

declare global {
  interface Window {
    __werkReplayIntro?: () => void;
  }
}

export function initIntro(): Promise<void> {
  const splash = document.querySelector<HTMLElement>('[data-intro-splash]');
  const root = document.documentElement;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const soundToast =
    document.querySelector<HTMLButtonElement>('[data-sound-toast]');
  const soundBtn =
    document.querySelector<HTMLButtonElement>('[data-intro-sound]');
  const skipBtn =
    document.querySelector<HTMLButtonElement>('[data-intro-skip]');

  if (!splash) return Promise.resolve();

  let chime: HTMLAudioElement | null = null;
  let finishing = false;
  let resolveDone: (() => void) | null = null;
  let fallbackTimer = 0;
  let endTimer = 0;

  function playStingerOnGesture() {
    if (!soundToast) return;
    soundToast.hidden = false;
    const trigger = () => {
      soundToast.hidden = true;
      ['pointerdown', 'keydown'].forEach((ev) =>
        removeEventListener(ev, trigger, true)
      );
      try {
        const s = new Audio('/sound/werk-stinger.mp3');
        s.volume = 0.72;
        s.play().catch(() => {});
      } catch {}
    };
    soundToast.addEventListener('click', trigger, { once: true });
    ['pointerdown', 'keydown'].forEach((ev) =>
      addEventListener(ev, trigger, true)
    );
  }

  function finish() {
    if (finishing) return;
    finishing = true;
    clearTimeout(fallbackTimer);
    clearTimeout(endTimer);
    splash!.classList.add('is-leaving');
    setTimeout(() => {
      splash!.hidden = true;
      splash!.classList.remove('is-leaving');
      root.removeAttribute('data-sp-go');
      document.body.style.overflow = '';
      dispatchEvent(new CustomEvent('werk-intro-done'));
      resolveDone?.();
    }, 560);
  }

  function runSequence(force = false): Promise<void> {
    if (reduced) {
      splash!.hidden = true;
      return Promise.resolve();
    }
    if (!force) {
      try {
        if (sessionStorage.getItem(SESSION_KEY) === '1') {
          splash!.hidden = true;
          return Promise.resolve();
        }
        sessionStorage.setItem(SESSION_KEY, '1');
      } catch {}
    }

    finishing = false;
    splash!.hidden = false;
    splash!.classList.remove('is-leaving');
    root.removeAttribute('data-sp-go');
    document.body.style.overflow = 'hidden';

    return new Promise((resolve) => {
      resolveDone = resolve;
      const startMotion = () => {
        if (root.hasAttribute('data-sp-go')) return;
        // Force reflow for replay
        void splash!.offsetWidth;
        root.setAttribute('data-sp-go', '');
        endTimer = window.setTimeout(finish, 2550);
      };

      try {
        chime = new Audio('/sound/werk-chime.mp3');
        chime.preload = 'auto';
        chime.volume = 0.85;
        chime.addEventListener('playing', startMotion, { once: true });
        fallbackTimer = window.setTimeout(startMotion, 380);
        const playPromise = chime.play();
        if (playPromise && typeof playPromise.catch === 'function') {
          playPromise.catch(() => {
            startMotion();
            if (soundBtn) soundBtn.hidden = false;
            playStingerOnGesture();
          });
        }
      } catch {
        startMotion();
      }
    });
  }

  skipBtn?.addEventListener('click', () => {
    chime?.pause();
    finish();
  });

  soundBtn?.addEventListener('click', () => {
    soundBtn.hidden = true;
    try {
      const a = new Audio('/sound/werk-chime.mp3');
      a.volume = 0.85;
      a.play().catch(() => {});
    } catch {}
  });

  addEventListener('keydown', (e) => {
    if (!splash.hidden && e.key === 'Escape') {
      chime?.pause();
      finish();
    }
  });

  window.__werkReplayIntro = () => {
    try {
      sessionStorage.removeItem(SESSION_KEY);
    } catch {}
    runSequence(true);
  };

  document
    .querySelectorAll<HTMLButtonElement>('[data-replay-intro]')
    .forEach((btn) => {
      btn.addEventListener('click', () => window.__werkReplayIntro?.());
    });

  return runSequence(false);
}
