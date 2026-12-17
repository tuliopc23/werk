import test from 'node:test';
import assert from 'node:assert/strict';
import { cacheControl, canonicalPath, notFoundPage } from '../src/policy.js';

test('hashed bundles are immutable, pages revalidate', () => {
  assert.match(cacheControl('/_astro/home.abc123.jpg', 200), /immutable/);
  assert.equal(cacheControl('/', 200), 'no-cache');
  assert.equal(cacheControl('/recursos', 200), 'no-cache');
  assert.equal(cacheControl('/en/features', 200), 'no-cache');
  assert.equal(cacheControl('/en/features/index.html', 200), 'no-cache');
});
test('files that can change are cached short', () => {
  assert.match(cacheControl('/sitemap-0.xml', 200), /max-age=3600/);
  assert.match(cacheControl('/robots.txt', 200), /max-age=3600/);
  assert.match(cacheControl('/og/home-pt.jpg', 200), /max-age=86400/);
  assert.match(cacheControl('/fonts/akzidenz-700.woff2', 200), /max-age=2592000/);
});
test('errors are never cached', () => {
  assert.equal(cacheControl('/nope', 404), 'no-store');
  assert.equal(cacheControl('/', 500), 'no-store');
});
test('trailing slashes redirect to the canonical address', () => {
  assert.equal(canonicalPath('/recursos/'), '/recursos');
  assert.equal(canonicalPath('/en/features/'), '/en/features');
  assert.equal(canonicalPath('/'), null);
  assert.equal(canonicalPath('/recursos'), null);
});
test('misses under /en get the English page', () => {
  assert.equal(notFoundPage('/en'), '/en/404/');
  assert.equal(notFoundPage('/en/nothing'), '/en/404/');
  assert.equal(notFoundPage('/nada'), '/404.html');
  assert.equal(notFoundPage('/english'), '/404.html');
});
