import { defineConfig } from 'astro/config';
import sitemap from '@astrojs/sitemap';

const site = (process.env.SITE_URL ?? 'https://werk.example').replace(/\/$/, '');

const pairs = [
  ['/', '/en'],
  ['/recursos', '/en/features'],
  ['/reproducao', '/en/playback'],
  ['/apps', '/en/apps'],
  ['/roadmap', '/en/roadmap'],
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
