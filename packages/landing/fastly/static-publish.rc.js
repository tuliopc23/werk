/** @type {import('@fastly/compute-js-static-publish').StaticPublishRc} */
const rc = {
  storageMode: 'kv-store',
  kvStore: { kvStoreName: 'werk-site-static' },
  publishId: 'default',
  defaultCollectionName: 'live',
  staticPublisherWorkingDir: './static-publisher',
  generatedFrom: { template: 'plain', staticPublishVersion: '8.1.1', generatedAt: '2026-12-15' },
};

export default rc;
