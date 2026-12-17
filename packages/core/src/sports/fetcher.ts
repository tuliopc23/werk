export type GetJson = (url: string, ttlSeconds: number) => Promise<unknown>;

/**
 * A small cache over fetch: one request per address at a time, and the last
 * answer when the source fails.
 */
export function cachedFetcher(
  load: (url: string) => Promise<unknown>,
  max = 300
): GetJson {
  const kept = new Map<string, { at: number; value: unknown }>();
  const pending = new Map<string, Promise<unknown>>();
  let running = 0;
  const waiting: (() => void)[] = [];
  const limited = async (url: string) => {
    if (running >= 6) await new Promise<void>((go) => waiting.push(go));
    else running++;
    try {
      return await load(url);
    } finally {
      const next = waiting.shift();
      if (next) next();
      else running--;
    }
  };
  return (url, ttlSeconds) => {
    const found = kept.get(url);
    if (found && Date.now() - found.at < ttlSeconds * 1000)
      return Promise.resolve(found.value);
    let asked = pending.get(url);
    if (!asked) {
      asked = limited(url)
        .then((value) => {
          kept.delete(url);
          kept.set(url, { at: Date.now(), value });
          if (kept.size > max) kept.delete(kept.keys().next().value as string);
          return value;
        })
        .catch((error) => {
          if (found) return found.value;
          throw error;
        })
        .finally(() => pending.delete(url));
      pending.set(url, asked);
    }
    return asked;
  };
}
