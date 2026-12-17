/// <reference types="@fastly/js-compute" />
import { PublisherServer } from '@fastly/compute-js-static-publish';
import rc from '../static-publish.rc.js';
import { SECURITY_HEADERS, cacheControl, canonicalPath, notFoundPage } from './policy.js';

const publisherServer = PublisherServer.fromStaticPublishRc(rc);

// eslint-disable-next-line no-restricted-globals
addEventListener('fetch', (event) => event.respondWith(handleRequest(event)));

async function handleRequest(event) {
  const request = event.request;
  if (request.method !== 'GET' && request.method !== 'HEAD') {
    return finish(request, new Response('Method not allowed', { status: 405, headers: { Allow: 'GET, HEAD' } }));
  }

  const url = new URL(request.url);
  const canonical = canonicalPath(url.pathname);
  if (canonical) {
    return new Response(null, { status: 301, headers: { Location: canonical + url.search, 'Cache-Control': 'public, max-age=3600' } });
  }

  const selection = publisherServer.resolveCollection(request);
  if (selection.response != null) return selection.response;

  const { response, fillPromise } = await publisherServer.serveRequestStreaming(request, {
    collectionName: selection.collectionName,
    pathname: selection.pathname,
    fallback: false,
  });
  event.waitUntil(fillPromise);
  if (response != null) return finish(request, response);

  // A miss: answer 404 with the branded page for the language of the path.
  const page = await publisherServer.serveRequestStreaming(request, {
    collectionName: selection.collectionName,
    pathname: notFoundPage(url.pathname),
    fallback: false,
  });
  event.waitUntil(page.fillPromise);
  const body = page.response ? page.response.body : 'Not found';
  const headers = new Headers(page.response ? page.response.headers : { 'Content-Type': 'text/plain; charset=utf-8' });
  return finish(request, new Response(body, { status: 404, headers }));
}

function finish(request, response) {
  const { pathname } = new URL(request.url);
  const headers = new Headers(response.headers);
  for (const [name, value] of Object.entries(SECURITY_HEADERS)) headers.set(name, value);
  headers.set('Cache-Control', cacheControl(pathname, response.status));
  headers.append('Vary', 'Accept-Encoding');
  return new Response(response.body, { status: response.status, headers });
}
