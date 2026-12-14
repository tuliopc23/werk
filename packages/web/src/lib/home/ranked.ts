/**
 * Whether a row's order is a ranking, going by its catalog's name: a chart,
 * a top list, what is popular or trending. Only such rows number their cards;
 * a number on any other row would rank what isn't ranked.
 */
const RANKED =
  /\b(top|popular|popularity|trending|charts?|ranked|ranking|most[ -](?:watched|viewed|popular)|best[ -](?:rated|of))\b|\btop[ -]?\d+\b|\b\d+\s*best\b/i;

export function isRanked(name: string | null | undefined): boolean {
  return !!name && RANKED.test(name);
}

/** Numbers shown on a ranked row's cards: its first ten, as a chart reads. */
export const RANKED_SHOWN = 10;
