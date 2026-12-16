import { defineConfig } from 'astro/config';
import sitemap from '@astrojs/sitemap';

// The real domain comes from SITE_URL at build time. Until then the placeholder keeps canonicals consistent,
// and scripts/werk/deploy-site.sh refuses to publish a build made with it.
const site = (process.env.SITE_URL ?? 'https://werk.example').replace(/\/$/, '');

// pt-BR and English slugs differ (/recursos, /en/features), so the sitemap integration cannot pair them
// by path. The pairs are listed here, from the same table the pages use.
const pairs = [
  ['/', '/en'],
  ['/recursos', '/en/features'],
  ['/conectar', '/en/connect'],
];
const alt = new Map();
for (const [pt, en] of pairs) {
  const links = [
    { url: site + (pt === '/' ? '/' : pt), lang: 'pt-BR' },
    { url: site + en, lang: 'en' },
  ];
  alt.set(site + (pt === '/' ? '/' : pt), links);
  alt.set(site + en, links);
}
const hidden = ['/404', '/en/404', '/termos', '/privacidade', '/en/terms', '/en/privacy'];

export default defineConfig({
  site,
  output: 'static',
  devToolbar: { enabled: false },
  trailingSlash: 'never',
  build: { format: 'directory' },
  i18n: { defaultLocale: 'pt', locales: ['pt', 'en'], routing: { prefixDefaultLocale: false } },
  integrations: [
    sitemap({
      filter: (page) => !hidden.some((h) => page.replace(/\/$/, '') === site + h),
      serialize(item) {
        const key = item.url.replace(/\/$/, '') || item.url;
        const links = alt.get(item.url) ?? alt.get(key) ?? alt.get(key + '/');
        if (links) item.links = [...links, { url: links[0].url, lang: 'x-default' }];
        return item;
      },
    }),
  ],
});
