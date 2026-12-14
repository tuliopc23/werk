/**
 * How the user arranged their home rows: an order, rows pinned to the top and
 * rows hidden. It follows the account, so every device shows the same home.
 *
 * A row is named by its id: `resume`, `next-up`, `live`, `upcoming` or
 * `view:<library id>`. A row the layout doesn't know yet, such as a library
 * added since, takes its built-in place beside its neighbours. The sports row
 * of older layouts is now part of `live`, so it reads as that row.
 */
export interface HomeLayout {
  /** Every row the user has placed, top first. */
  order: readonly string[];
  pinned: readonly string[];
  hidden: readonly string[];
}

export const DEFAULT_LAYOUT: HomeLayout = { order: [], pinned: [], hidden: [] };

const PIN = '+';
const HIDE = '-';
/** Rows merged into another since, read as the row they joined. */
const MERGED: Record<string, string> = { sports: 'live' };

/** Kept as `id,+pinned,-hidden`; absent is the built-in home. */
export function parseLayout(raw: string | undefined): HomeLayout {
  if (!raw) return DEFAULT_LAYOUT;
  const order: string[] = [];
  const pinned: string[] = [];
  const hidden: string[] = [];
  for (const entry of raw.split(',')) {
    const mark = entry[0];
    const named = mark === PIN || mark === HIDE ? entry.slice(1) : entry;
    const id = MERGED[named] ?? named;
    if (!id || order.includes(id)) continue;
    order.push(id);
    if (mark === PIN) pinned.push(id);
    if (mark === HIDE) hidden.push(id);
  }
  return { order, pinned, hidden };
}

export function formatLayout(layout: HomeLayout): string | undefined {
  if (!layout.order.length) return undefined;
  return layout.order
    .map((id) =>
      layout.hidden.includes(id)
        ? HIDE + id
        : layout.pinned.includes(id)
          ? PIN + id
          : id
    )
    .join(',');
}

export interface ArrangedRow {
  id: string;
  pinned: boolean;
  hidden: boolean;
}

/**
 * Every row on offer, in the user's order with pinned rows first. Hidden rows
 * stay in the list, for the editor to show them; `shownRows` leaves them out.
 */
export function arrangeRows(
  offered: readonly string[],
  layout: HomeLayout
): ArrangedRow[] {
  const ids = layout.order.filter((id) => offered.includes(id));
  // A new row goes after the nearest row above it in the built-in order.
  offered.forEach((id, index) => {
    if (ids.includes(id)) return;
    const above = offered
      .slice(0, index)
      .reverse()
      .find((other) => ids.includes(other));
    ids.splice(above === undefined ? 0 : ids.indexOf(above) + 1, 0, id);
  });
  const rows = ids.map((id) => ({
    id,
    pinned: layout.pinned.includes(id) && !layout.hidden.includes(id),
    hidden: layout.hidden.includes(id),
  }));
  return [...rows.filter((r) => r.pinned), ...rows.filter((r) => !r.pinned)];
}

export const shownRows = (offered: readonly string[], layout: HomeLayout) =>
  arrangeRows(offered, layout)
    .filter((row) => !row.hidden)
    .map((row) => row.id);

/**
 * The layout after the editor changed the rows on offer, keeping the places
 * of rows not on offer now (next up while merged, live TV while off) where
 * `keep` says they may come back.
 */
export function saveRows(
  rows: readonly ArrangedRow[],
  before: HomeLayout,
  keep: (id: string) => boolean = () => true
): HomeLayout {
  const order = rows.map((r) => r.id);
  const pinned = rows.filter((r) => r.pinned).map((r) => r.id);
  const hidden = rows.filter((r) => r.hidden).map((r) => r.id);
  before.order.forEach((id, index) => {
    if (order.includes(id) || !keep(id)) return;
    const above = before.order
      .slice(0, index)
      .reverse()
      .find((other) => order.includes(other));
    order.splice(above === undefined ? 0 : order.indexOf(above) + 1, 0, id);
    if (before.pinned.includes(id)) pinned.push(id);
    if (before.hidden.includes(id)) hidden.push(id);
  });
  return { order, pinned, hidden };
}

/** Swaps a row with its neighbour, never across the line under pinned rows. */
export function moveRow(
  rows: readonly ArrangedRow[],
  id: string,
  by: -1 | 1
): ArrangedRow[] {
  const from = rows.findIndex((r) => r.id === id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= rows.length) return [...rows];
  if (rows[from].pinned !== rows[to].pinned) return [...rows];
  const next = [...rows];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

export const canMove = (
  rows: readonly ArrangedRow[],
  id: string,
  by: -1 | 1
): boolean => {
  const from = rows.findIndex((r) => r.id === id);
  const to = rows[from + by];
  return from >= 0 && !!to && to.pinned === rows[from].pinned;
};

/** Pinning shows a row and puts it last among the pinned; unpinning puts it first after them. */
export function setPinned(
  rows: readonly ArrangedRow[],
  id: string,
  pinned: boolean
): ArrangedRow[] {
  const row = rows.find((r) => r.id === id);
  if (!row || row.pinned === pinned) return [...rows];
  const others = rows.filter((r) => r.id !== id);
  const at = others.filter((r) => r.pinned).length;
  const next = [...others];
  next.splice(at, 0, { ...row, pinned, hidden: pinned ? false : row.hidden });
  return next;
}

/** Hiding unpins a row, which then sits first after the pinned ones. */
export function setHidden(
  rows: readonly ArrangedRow[],
  id: string,
  hidden: boolean
): ArrangedRow[] {
  const row = rows.find((r) => r.id === id);
  if (!row || row.hidden === hidden) return [...rows];
  const unpinned = hidden && row.pinned ? setPinned(rows, id, false) : rows;
  return unpinned.map((r) => (r.id === id ? { ...r, hidden } : r));
}
