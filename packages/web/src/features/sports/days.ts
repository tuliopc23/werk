/** Days and months as `YYYY-MM-DD` and `YYYY-MM`, in the device's own zone. */
const pad = (n: number) => String(n).padStart(2, '0');
const format = (d: Date) =>
  `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

export const today = () => format(new Date());

export function addDays(day: string, by: number): string {
  const [y, m, d] = day.split('-').map(Number);
  return format(new Date(y, m - 1, d + by, 12));
}

export function addMonths(month: string, by: number): string {
  const [y, m] = month.split('-').map(Number);
  return format(new Date(y, m - 1 + by, 1)).slice(0, 7);
}

export const thisMonth = () => today().slice(0, 7);

/** Midday of a day or month, so a zone never moves it to its neighbour. */
export const noon = (day: string) =>
  // eslint-disable-next-line lingui/no-unlocalized-strings
  `${day.length === 7 ? `${day}-15` : day}T12:00:00`;
