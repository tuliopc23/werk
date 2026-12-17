export type WerkTheme = 'system' | 'light' | 'dark';

export function savedWerkTheme(): WerkTheme {
  try {
    const saved = localStorage.getItem('werk-theme');
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {}
  return 'system';
}

/** Werk's light and dark themes: the saved choice, else the system's. */
export function applyWerkTheme(choice: WerkTheme) {
  try {
    if (choice === 'system') localStorage.removeItem('werk-theme');
    else localStorage.setItem('werk-theme', choice);
  } catch {}
  const light =
    choice === 'light' ||
    (choice === 'system' &&
      window.matchMedia('(prefers-color-scheme: light)').matches);
  const root = document.documentElement;
  root.setAttribute('data-werk-theme', light ? 'light' : 'dark');
  root.style.backgroundColor = light ? '#f2f0ea' : '#141413';
}
