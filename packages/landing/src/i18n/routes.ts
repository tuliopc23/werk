import type { Lang } from './index';

/** One table for every page: paths, indexing and share image. Header, footer, SEO, sitemap and the checker read it. */
export type PageId = 'home' | 'features' | 'connect' | 'terms' | 'privacy' | 'notfound';

export type Route = {
  path: Record<Lang, string>;
  /** false keeps the page out of the sitemap and adds noindex */
  indexable: boolean;
  /** file name in public/og, without the language suffix */
  og: string;
  /** shown in breadcrumbs, after Home */
  crumb: boolean;
};

export const routes: Record<PageId, Route> = {
  home: { path: { pt: '/', en: '/en' }, indexable: true, og: 'home', crumb: false },
  features: { path: { pt: '/recursos', en: '/en/features' }, indexable: true, og: 'features', crumb: true },
  connect: { path: { pt: '/conectar', en: '/en/connect' }, indexable: true, og: 'connect', crumb: true },
  // Legal pages stay out of search until the real text replaces the draft.
  terms: { path: { pt: '/termos', en: '/en/terms' }, indexable: false, og: 'home', crumb: true },
  privacy: { path: { pt: '/privacidade', en: '/en/privacy' }, indexable: false, og: 'home', crumb: true },
  notfound: { path: { pt: '/404', en: '/en/404' }, indexable: false, og: 'home', crumb: false },
};

export const pageIds = Object.keys(routes) as PageId[];
export const hreflang: Record<Lang, string> = { pt: 'pt-BR', en: 'en' };

export const PLACEHOLDER_SITE = 'https://werk.example';
export const siteOrigin = (site?: URL | string): string => String(site ?? PLACEHOLDER_SITE).replace(/\/$/, '');
export const urlFor = (site: URL | string | undefined, page: PageId, lang: Lang): string => {
  const p = routes[page].path[lang];
  return siteOrigin(site) + (p === '/' ? '/' : p);
};
export const ogFor = (site: URL | string | undefined, page: PageId, lang: Lang): string =>
  `${siteOrigin(site)}/og/${routes[page].og}-${lang}.jpg`;
