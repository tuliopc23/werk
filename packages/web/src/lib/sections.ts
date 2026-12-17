/**
 * The navigation's two groups of pages: Live holds live TV and sports, and
 * Library holds what the user keeps. Each group is one entry in the
 * navigation, which opens the group's page the user saw last.
 */
export type Section = 'live' | 'library';

/** Each group's pages by their root path, in the order they are listed. */
export const SECTION_PAGES: Record<Section, readonly string[]> = {
  live: ['/live', '/sports'],
  library: ['/favourites', '/history', '/downloads', '/calendar'],
};

const within = (pathname: string, root: string) =>
  pathname === root || pathname.startsWith(`${root}/`);

/** The group page `pathname` belongs to, with its root path. */
export function sectionPage(
  pathname: string
): { section: Section; root: string } | null {
  for (const section of Object.keys(SECTION_PAGES) as Section[]) {
    const root = SECTION_PAGES[section].find((r) => within(pathname, r));
    if (root) return { section, root };
  }
  return null;
}

const last: Partial<Record<Section, string>> = {};

/** Remembers the group page being shown, for its entry to open again. */
export function noteSectionPage(pathname: string): void {
  const page = sectionPage(pathname);
  if (page) last[page.section] = page.root;
}

/** The page a group's entry opens: the last one seen while still offered, else the first offered. */
export function sectionStart(
  section: Section,
  offered: readonly string[]
): string | undefined {
  const seen = last[section];
  return seen && offered.includes(seen) ? seen : offered[0];
}
