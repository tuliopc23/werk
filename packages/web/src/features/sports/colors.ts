const rgb = (hex: string) =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
const linear = (c: number) =>
  c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;

function lab(hex: string) {
  const [r, g, b] = rgb(hex).map(linear);
  const f = (t: number) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  const x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
  const y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
  const z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}

const apart = (a: string, b: string) => {
  const [x, y] = [lab(a), lab(b)];
  return Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]);
};

/** A club colour that shows on the page's surface, else the fallback. */
function visible(
  colors: (string | undefined)[],
  surface: string,
  taken?: string
) {
  return colors.find(
    (c) => c && apart(c, surface) >= 30 && (!taken || apart(c, taken) >= 22)
  );
}

/** The two bar colours of a match, kept apart from each other and from the page. */
export function barColors(
  home: { color?: string; altColor?: string } | undefined,
  away: { color?: string; altColor?: string } | undefined,
  light: boolean
) {
  const surface = light ? '#fbfaf7' : '#1b1b19';
  const first = visible([home?.color, home?.altColor], surface);
  const second = visible([away?.color, away?.altColor], surface, first);
  return {
    home: first ?? 'var(--werk-signal)',
    away: second ?? 'var(--werk-ink-2)',
  };
}
