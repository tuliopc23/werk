/// <reference types="@fastly/js-compute" />
import { PublisherServer } from '@fastly/compute-js-static-publish';
import rc from '../static-publish.rc.js';
const publisherServer = PublisherServer.fromStaticPublishRc(rc);

// eslint-disable-next-line no-restricted-globals
addEventListener('fetch', (event) => event.respondWith(handleRequest(event)));
async function handleRequest(event) {
  const request = event.request;
  if (request.method !== 'GET' && request.method !== 'HEAD') {
    return finish(
      request,
      new Response('Method not allowed', {
        status: 405,
        headers: { Allow: 'GET, HEAD' },
      })
    );
  }

  const selection = publisherServer.resolveCollection(request);
  if (selection.response != null) {
    return selection.response;
  }

  const { response, fillPromise } = await publisherServer.serveRequestStreaming(
    request,
    {
      collectionName: selection.collectionName,
      pathname: selection.pathname,
      fallback: false,
    }
  );
  event.waitUntil(fillPromise);
  if (response != null) {
    return finish(request, response);
  }

  const fallback = await publisherServer.serveFallbackStreaming(request, {
    collectionName: selection.collectionName,
  });
  event.waitUntil(fallback.fillPromise);
  return finish(
    request,
    fallback.response ?? new Response('Not found', { status: 404 })
  );
}

const SECURITY_HEADERS = {
  'Strict-Transport-Security': 'max-age=31536000',
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'SAMEORIGIN',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), geolocation=()',
};

// Hashed bundles never change. index.html revalidates on every load so a new
// publish shows up straight away; icons and sounds are good for a day.
function cacheControl(pathname, status) {
  if (status !== 200 && status !== 206 && status !== 304) return 'no-store';
  if (pathname.startsWith('/static/'))
    return 'public, max-age=31536000, immutable';
  if (pathname.endsWith('/') || pathname.endsWith('.html')) return 'no-cache';
  return 'public, max-age=86400, stale-while-revalidate=604800';
}

async function finish(request, response) {
  const { pathname } = new URL(request.url);
  const headers = new Headers(response.headers);
  for (const [name, value] of Object.entries(SECURITY_HEADERS))
    headers.set(name, value);
  headers.set('Cache-Control', cacheControl(pathname, response.status));
  headers.append('Vary', 'Accept-Encoding');

  // Safari only plays media from a server that answers Range requests.
  const media = /^(audio|video)\//.test(headers.get('Content-Type') ?? '');
  if (media && response.status === 200) {
    headers.set('Accept-Ranges', 'bytes');
    const range = /^bytes=(\d*)-(\d*)$/.exec(
      request.headers.get('Range') ?? ''
    );
    if (range && (range[1] || range[2])) {
      const data = await response.arrayBuffer();
      const size = data.byteLength;
      const start = range[1]
        ? Number(range[1])
        : Math.max(size - Number(range[2]), 0);
      const end =
        range[1] && range[2] ? Math.min(Number(range[2]), size - 1) : size - 1;
      if (start >= size || start > end) {
        headers.set('Content-Range', `bytes */${size}`);
        headers.delete('Content-Length');
        return new Response(null, { status: 416, headers });
      }
      headers.set('Content-Range', `bytes ${start}-${end}/${size}`);
      headers.set('Content-Length', String(end - start + 1));
      return new Response(data.slice(start, end + 1), { status: 206, headers });
    }
  }
  return new Response(response.body, { status: response.status, headers });
}
