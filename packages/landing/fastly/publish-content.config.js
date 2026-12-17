/** @type {import('@fastly/compute-js-static-publish').PublishContentConfig} */
const config = {
  // The Astro build of packages/landing.
  rootDir: '../dist',
  contentCompression: ['br', 'gzip'],
  contentTypes: [{ test: /\.webmanifest$/, contentType: 'application/manifest+json', text: true }],
  server: {
    staticItems: [],
    allowedEncodings: ['br', 'gzip'],
    // Pages are static directories (recursos/index.html). Misses are answered in src/index.js, per language.
    spaFile: false,
    notFoundPageFile: false,
    autoExt: ['.html', '.htm'],
    autoIndex: ['index.html', 'index.htm'],
  },
};

export default config;
