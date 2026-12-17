// Writes changed watch state into cached responses, so cards show it without
// fetching their lists again.

export type UserDataChanges = ReadonlyMap<string, object>;

/**
 * `data` with each changed item's `UserData` merged in, wherever the item sits
 * in it: an item, a list, a page of a list or pages of pages. The same object
 * comes back where nothing changed.
 */
export function patchUserData<T>(data: T, changes: UserDataChanges): T {
  if (Array.isArray(data)) {
    let changed = false;
    const next = data.map((entry) => {
      const patched = patchUserData(entry, changes);
      if (patched !== entry) changed = true;
      return patched;
    });
    return changed ? (next as T) : data;
  }
  if (!data || typeof data !== 'object') return data;
  const object = data as Record<string, unknown>;
  const change =
    typeof object.Id === 'string' ? changes.get(object.Id) : undefined;
  if (change)
    return {
      ...object,
      UserData: { ...(object.UserData as object | undefined), ...change },
    } as T;
  // eslint-disable-next-line lingui/no-unlocalized-strings -- field names
  for (const key of ['Items', 'pages']) {
    if (!Array.isArray(object[key])) continue;
    const next = patchUserData(object[key], changes);
    if (next !== object[key]) return { ...object, [key]: next } as T;
  }
  return data;
}
