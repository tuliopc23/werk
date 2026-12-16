import { getChangelogEntries, source } from '@/lib/source';
import { findPath } from 'fumadocs-core/page-tree';
import {
  createSearchAPI,
  type AdvancedIndex,
} from 'fumadocs-core/search/server';

export const revalidate = false;

function buildSearchApi() {
  return Promise.all(
    source.getPages().map(
      async (page): Promise<AdvancedIndex> => ({
        id: page.url,
        title: page.data.title,
        description: page.data.description,
        url: page.url,
        breadcrumbs: docsBreadcrumbs(page.url),
        structuredData: await page.data.structuredData(),
      })
    )
  ).then((docIndexes) =>
    Promise.all(
      getChangelogEntries().map(
        async (page): Promise<AdvancedIndex> => ({
          id: page.url,
          title: page.data.version
            ? `${page.data.title} (v${page.data.version})`
            : page.data.title,
          description: page.data.description,
          url: page.url,
          breadcrumbs: ['Changelog'],
          structuredData: await page.data.structuredData(),
        })
      )
    ).then((changelogIndexes) =>
      createSearchAPI('advanced', {
        language: 'english',
        indexes: [...docIndexes, ...changelogIndexes],
      })
    )
  );
}

let searchApiPromise: ReturnType<typeof buildSearchApi> | undefined;

export async function GET(request: Request) {
  searchApiPromise ??= buildSearchApi();
  const { staticGET } = await searchApiPromise;
  return staticGET();
}

function docsBreadcrumbs(url: string): string[] | undefined {
  const tree = source.getPageTree();
  const path = findPath(
    tree.children,
    (node) => node.type === 'page' && node.url === url
  );
  if (!path) return undefined;

  path.pop(); // the page itself
  return [tree.name, ...path.map((node) => node.name)].filter(
    (name): name is string => typeof name === 'string' && name.length > 0
  );
}
