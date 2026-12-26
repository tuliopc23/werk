/** Normalize a title or search query for accent-insensitive comparison. */
export function normalizeQuery(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
}

function matchTier(title: string, normQuery: string): number {
  const norm = normalizeQuery(title);
  if (!norm || !normQuery) return 4;
  if (norm === normQuery) return 0;
  if (norm.startsWith(normQuery)) return 1;
  if (` ${norm} `.includes(` ${normQuery} `)) return 2;
  if (norm.includes(normQuery)) return 3;
  return 4;
}

/**
 * Stable sort that puts exact matches on top, followed by prefix and
 * whole-word matches, while preserving server order within each tier.
 */
export function rankExactFirst<T>(
  items: readonly T[],
  query: string,
  nameOf: (item: T) => string
): T[] {
  const normQuery = normalizeQuery(query);
  if (!normQuery || items.length < 2) return [...items];
  return items
    .map((item, idx) => ({ item, idx, tier: matchTier(nameOf(item), normQuery) }))
    .sort((a, b) => a.tier - b.tier || a.idx - b.idx)
    .map((x) => x.item);
}

/** Classic Levenshtein edit distance between two short normalized strings. */
export function editDistance(a: string, b: string): number {
  if (a === b) return 0;
  if (!a.length) return b.length;
  if (!b.length) return a.length;
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  let curr = new Array<number>(b.length + 1);
  for (let i = 1; i <= a.length; i++) {
    curr[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      curr[j] = Math.min(
        prev[j] + 1,
        curr[j - 1] + 1,
        prev[j - 1] + cost
      );
    }
    [prev, curr] = [curr, prev];
  }
  return prev[b.length];
}

/** Produces a relaxed prefix query to ask the server for near-miss hints. */
export function relaxedPrefix(query: string): string {
  const clean = query.trim();
  if (clean.length < 3) return '';
  const words = clean.split(/\s+/);
  if (words.length > 1) return words.slice(0, -1).join(' ');
  return clean.slice(0, Math.max(2, Math.ceil(clean.length * 0.6)));
}

/**
 * Picks up to `max` close "Did you mean" suggestions from a pool of candidate
 * titles (relaxed server hints, recent searches, league names).
 */
export function didYouMeanCandidates(
  query: string,
  pool: readonly string[],
  max = 4
): string[] {
  const normQ = normalizeQuery(query);
  if (normQ.length < 2) return [];
  const maxDist = Math.max(2, Math.floor(normQ.length * 0.45));
  const seen = new Set<string>();
  const scored: { label: string; score: number }[] = [];

  for (const raw of pool) {
    const label = raw.trim();
    const norm = normalizeQuery(label);
    if (!norm || norm === normQ || seen.has(norm)) continue;
    seen.add(norm);

    const dist = editDistance(normQ, norm);
    const prefixMatch = norm.startsWith(normQ.slice(0, Math.min(3, normQ.length)));
    // Also check individual words for multi-word titles
    const bestWordDist = Math.min(
      dist,
      ...norm.split(' ').map((w) => editDistance(normQ, w))
    );
    if (bestWordDist <= maxDist || (prefixMatch && dist <= maxDist + 4)) {
      scored.push({
        label,
        score: bestWordDist * 10 + (prefixMatch ? 0 : 3) + Math.abs(norm.length - normQ.length),
      });
    }
  }

  return scored
    .sort((a, b) => a.score - b.score)
    .slice(0, max)
    .map((x) => x.label);
}
