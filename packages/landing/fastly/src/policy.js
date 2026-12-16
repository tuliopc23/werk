// Pure rules for the landing edge service. No Fastly imports, so `node --test` can run them.

export const SECURITY_HEADERS = {
  'Strict-Transport-Security': 'max-age=31536000',
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'SAMEORIGIN',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), geolocation=(), microphone=()',
};

/** Hashed bundles never change. Pages revalidate. Everything else is cached for a day or an hour. */
export function cacheControl(pathname, status) {
  if (status !== 200 && status !== 206 && status !== 304) return 'no-store';
  if (pathname.startsWith('/_astro/')) return 'public, max-age=31536000, immutable';
  if (pathname.startsWith('/fonts/')) return 'public, max-age=2592000, stale-while-revalidate=604800';
  if (pathname.startsWith('/og/')) return 'public, max-age=86400, stale-while-revalidate=604800';
  if (/^\/(sitemap[^/]*\.xml|robots\.txt|site\.webmanifest)$/.test(pathname)) return 'public, max-age=3600, stale-while-revalidate=86400';
  if (pathname === '/' || pathname.endsWith('.html') || !/\.[a-z0-9]+$/i.test(pathname)) return 'no-cache';
  return 'public, max-age=86400, stale-while-revalidate=604800';
}

/** Pages live at their no-trailing-slash address. Returns the canonical path, or null when none is needed. */
export function canonicalPath(pathname) {
  if (pathname.length > 1 && pathname.endsWith('/') && !/\.[a-z0-9]+\/$/i.test(pathname)) return pathname.replace(/\/+$/, '');
  return null;
}

/** A miss under /en gets the English page. */
export function notFoundPage(pathname) {
  return pathname === '/en' || pathname.startsWith('/en/') ? '/en/404/' : '/404.html';
}
