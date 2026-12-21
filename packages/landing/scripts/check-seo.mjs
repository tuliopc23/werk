#!/usr/bin/env node
// Reads dist/ and checks what search engines and share previews read.
//   pnpm build && pnpm check:seo            (add --strict to fail on a placeholder domain)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dist = path.join(root, 'dist');
const strict = process.argv.includes('--strict');
const problems = [];
const notes = [];
const fail = (page, msg) => problems.push(`${page}: ${msg}`);

if (!fs.existsSync(dist)) { console.error('No dist/. Run pnpm build first.'); process.exit(2); }

const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name)) : [path.join(d, e.name)]));
const pages = walk(dist).filter((f) => f.endsWith('.html')).filter((f) => !f.includes(`${path.sep}og-card${path.sep}`));
const urlOf = (file) => {
  const rel = path.relative(dist, file).split(path.sep).join('/');
  if (rel === 'index.html') return '/';
  return '/' + rel.replace(/\/index\.html$/, '').replace(/\.html$/, '');
};

const attr = (tag, name) => (tag.match(new RegExp(`${name}="([^"]*)"`)) ?? [])[1];
const tags = (html, re) => html.match(re) ?? [];
const decode = (s) => s.replace(/&amp;/g, '&').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>');

const data = new Map();
for (const file of pages) {
  const url = urlOf(file);
  const html = fs.readFileSync(file, 'utf8');
  const head = html.slice(0, html.indexOf('</head>'));
  const title = decode((head.match(/<title>\s*([\s\S]*?)\s*<\/title>/) ?? [])[1] ?? '');
  const description = decode(attr(tags(head, /<meta name="description"[^>]*>/g)[0] ?? '', 'content') ?? '');
  const canonical = attr(tags(head, /<link rel="canonical"[^>]*>/g)[0] ?? '', 'href');
  const robots = attr(tags(head, /<meta name="robots"[^>]*>/g)[0] ?? '', 'content') ?? '';
  const alternates = tags(head, /<link rel="alternate" hreflang[^>]*>/g).map((t) => ({ lang: attr(t, 'hreflang'), href: attr(t, 'href') }));
  const ogImage = attr(tags(head, /<meta property="og:image"[^>]*>/g)[0] ?? '', 'content');
  const lang = (html.match(/<html[^>]*lang="([^"]+)"/) ?? [])[1];
  const h1 = (html.match(/<h1[\s>]/g) ?? []).length;
  const ld = tags(head, /<script type="application\/ld\+json"[^>]*>[\s\S]*?<\/script>/g).map((s) => s.replace(/^<script[^>]*>|<\/script>$/g, ''));
  data.set(url, { file, html, title, description, canonical, robots, alternates, ogImage, lang, h1, ld });
}

const sitemap = fs.existsSync(path.join(dist, 'sitemap-0.xml')) ? fs.readFileSync(path.join(dist, 'sitemap-0.xml'), 'utf8') : '';
const sitemapUrls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
if (!sitemapUrls.length) fail('sitemap', 'sitemap-0.xml missing or empty');
const sitemapBlocks = new Map();
for (const m of sitemap.matchAll(/<url>([\s\S]*?)<\/url>/g)) {
  const loc = (m[1].match(/<loc>([^<]+)<\/loc>/) ?? [])[1];
  const links = [...m[1].matchAll(/<xhtml:link[^>]*hreflang="([^"]+)"[^>]*href="([^"]+)"/g)].map((x) => ({ lang: x[1], href: x[2] }));
  sitemapBlocks.set(loc, links);
}

const FORBIDDEN = /aiostreams|stremio|debrid|jellyfin|torrentio|torrent\b/i;
const indexable = [];
for (const [url, p] of data) {
  const isNotFound = /\/404$|^\/404$/.test(url);
  const name = url;
  if (p.h1 !== 1) fail(name, `${p.h1} <h1> elements (want 1)`);
  if (!p.title) fail(name, 'no <title>');
  else if (p.title.length > 62) fail(name, `title is ${p.title.length} characters (max 62)`);
  if (!p.description) fail(name, 'no meta description');
  else if (!isNotFound && p.description.length > 165) fail(name, `description is ${p.description.length} characters (max 165)`);
  if (!p.canonical || !/^https?:\/\//.test(p.canonical)) fail(name, 'canonical missing or not absolute');
  if (!p.lang) fail(name, 'no html lang');
  if (!p.ogImage) fail(name, 'no og:image');
  else {
    const f = path.join(dist, new URL(p.ogImage).pathname);
    if (!fs.existsSync(f)) fail(name, `og:image file missing: ${new URL(p.ogImage).pathname}`);
  }
  for (const j of p.ld) { try { JSON.parse(j); } catch { fail(name, 'JSON-LD does not parse'); } }
  if (FORBIDDEN.test(p.html.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/g, ''))) fail(name, 'a forbidden technical or competitor word is in the page');

  const noindex = /noindex/.test(p.robots);
  const inMap = sitemapUrls.some((u) => u === p.canonical);
  if (noindex && inMap) fail(name, 'noindex page is listed in the sitemap');
  if (!noindex) {
    indexable.push(url);
    if (!inMap) fail(name, 'indexable page is missing from the sitemap');
    if (p.alternates.length < 3) fail(name, 'hreflang alternates missing (need pt-BR, en and x-default)');
    if (!p.alternates.some((a) => a.href === p.canonical)) fail(name, 'hreflang does not include the page itself');
  }
  if (p.canonical && !strict && /werk\.example/.test(p.canonical)) notes.push('placeholder domain in use (set SITE_URL for the real build)');
  if (strict && /werk\.example/.test(p.canonical ?? '')) fail(name, 'canonical still points at the placeholder domain');
}

// hreflang must be reciprocal: if A names B as an alternate, B must name A.
const byCanonical = new Map([...data.values()].map((p) => [p.canonical, p]));
for (const [url, p] of data) {
  for (const a of p.alternates) {
    if (a.lang === 'x-default' || a.href === p.canonical) continue;
    const target = byCanonical.get(a.href);
    if (!target) { fail(url, `hreflang ${a.lang} points at ${a.href}, which is not a built page`); continue; }
    if (!target.alternates.some((b) => b.href === p.canonical)) fail(url, `hreflang is not reciprocal with ${a.href}`);
  }
}
// The sitemap must agree with the pages' own alternates.
for (const [loc, links] of sitemapBlocks) {
  const p = byCanonical.get(loc);
  if (!p) { fail('sitemap', `${loc} is not a built page`); continue; }
  for (const l of links) if (!p.alternates.some((a) => a.href === l.href && a.lang === l.lang)) fail('sitemap', `${loc}: ${l.lang} ${l.href} differs from the page`);
}

// Internal links resolve to a built page or file.
const exists = (p) => {
  const clean = p.split('#')[0].split('?')[0];
  if (!clean || clean === '/') return true;
  const f = path.join(dist, clean);
  return fs.existsSync(f) || fs.existsSync(f + '.html') || fs.existsSync(path.join(f, 'index.html'));
};
for (const [url, p] of data) {
  for (const m of p.html.matchAll(/<a [^>]*href="([^"]+)"/g)) {
    const href = m[1];
    if (/^(https?:|mailto:|tel:|#|javascript:)/.test(href)) continue;
    if (!exists(href)) fail(url, `broken internal link ${href}`);
  }
}

// robots.txt
const robots = fs.existsSync(path.join(dist, 'robots.txt')) ? fs.readFileSync(path.join(dist, 'robots.txt'), 'utf8') : '';
if (!/^Sitemap: https?:\/\//m.test(robots)) fail('robots.txt', 'no Sitemap line');

console.log(`checked ${data.size} pages, ${indexable.length} indexable, ${sitemapUrls.length} in the sitemap`);
for (const n of new Set(notes)) console.log('note:', n);
if (problems.length) { console.error(`\n${problems.length} problem(s):`); for (const p of problems) console.error(' -', p); process.exit(1); }
console.log('SEO check passed');
