const STORAGE_KEY = 'werk-landing-theme';

export function getEffectiveTheme(saved: string | null): 'dark' | 'light' {
  if (saved === 'light' || saved === 'dark') return saved;
  return 'dark';
}

export function applyTheme(theme: 'dark' | 'light') {
  document.documentElement.setAttribute('data-theme', theme);
  const meta = document.querySelector<HTMLMetaElement>(
    'meta[name="theme-color"]'
  );
  if (meta) meta.content = theme === 'light' ? '#f2f0ea' : '#141413';
  document
    .querySelectorAll<HTMLButtonElement>('[data-theme-toggle]')
    .forEach((btn) => {
      btn.setAttribute('aria-pressed', String(theme === 'light'));
    });
}

export function initTheme() {
  const current = (
    document.documentElement.getAttribute('data-theme') === 'light'
      ? 'light'
      : 'dark'
  ) as 'dark' | 'light';
  applyTheme(current);

  document
    .querySelectorAll<HTMLButtonElement>('[data-theme-toggle]')
    .forEach((btn) => {
      btn.addEventListener('click', () => {
        const now =
          document.documentElement.getAttribute('data-theme') === 'light'
            ? 'dark'
            : 'light';
        try {
          localStorage.setItem(STORAGE_KEY, now);
        } catch {}
        applyTheme(now);
      });
    });
}
