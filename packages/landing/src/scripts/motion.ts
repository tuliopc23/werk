import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { Flip } from 'gsap/Flip';
import { SplitText } from 'gsap/SplitText';
import Lenis from 'lenis';

gsap.registerPlugin(ScrollTrigger, Flip, SplitText);

const root = document.documentElement;
const motion = root.classList.contains('motion');
const $ = <T extends Element = HTMLElement>(s: string, c: ParentNode = document) => c.querySelector<T>(s);
const $$ = <T extends Element = HTMLElement>(s: string, c: ParentNode = document) => Array.from(c.querySelectorAll<T>(s));

const EASE = 'power3.out';
const EASE_IO = 'power3.inOut';
const desktop = () => matchMedia('(min-width: 1024px)').matches;

/* ---------------------------------------------------------------- scroll engine */
let lenis: Lenis | null = null;
if (motion) {
  lenis = new Lenis({ lerp: 0.1, wheelMultiplier: 0.95, smoothWheel: true });
  (window as unknown as { __lenis: Lenis }).__lenis = lenis;
  lenis.on('scroll', ScrollTrigger.update);
  gsap.ticker.add((t) => lenis!.raf(t * 1000));
  gsap.ticker.lagSmoothing(0);
}

/* ---------------------------------------------------------------- header + menu */
const burger = $<HTMLButtonElement>('[data-burger]');
const sheet = $('[data-sheet]');
function setMenu(open: boolean) {
  if (!burger || !sheet) return;
  burger.setAttribute('aria-expanded', String(open));
  sheet.hidden = !open;
  if (open) lenis?.stop();
  else lenis?.start();
  document.body.style.overflow = open ? 'hidden' : '';
}
burger?.addEventListener('click', () => setMenu(burger.getAttribute('aria-expanded') !== 'true'));
$$('[data-sheet-link]').forEach((a) => a.addEventListener('click', () => setMenu(false)));
addEventListener('keydown', (e) => { if (e.key === 'Escape') setMenu(false); });
matchMedia('(min-width: 1024px)').addEventListener('change', (e) => { if (e.matches) setMenu(false); });

/* in-page anchors go through the smooth scroller */
$$<HTMLAnchorElement>('a[href*="#"]').forEach((a) => {
  a.addEventListener('click', (e) => {
    const url = new URL(a.href, location.href);
    if (url.pathname.replace(/\/$/, '') !== location.pathname.replace(/\/$/, '')) return;
    const target = url.hash ? document.getElementById(url.hash.slice(1)) : null;
    if (!target) return;
    e.preventDefault();
    const isChapter = target.hasAttribute('data-chapter') || target.id === 'como';
    if (lenis) lenis.scrollTo(isChapter ? ($('[data-story]') as HTMLElement) : target, { offset: isChapter ? 0 : -96, duration: 1.4 });
    else target.scrollIntoView();
    history.replaceState(null, '', url.hash);
  });
});

if (!motion) {
  // reduced motion: everything is already in its final state
  $$('.gridlines i').forEach((i) => (i.style.opacity = '1'));
  lightsWatcher();
} else {
  document.fonts.ready.then(init);
}

/* the page is dark through the story and light after it */
function lightsWatcher() {
  const story = $('[data-story]');
  if (!story || !ScrollTrigger) return;
  const set = (p: number) => { root.dataset.lights = p >= 1 ? 'on' : 'off'; };
  const st = ScrollTrigger.create({ trigger: story, start: 'top top', end: 'bottom 40%', onUpdate: (s) => set(s.progress), onRefresh: (s) => set(s.progress) });
  set(st.progress);
}

function maskLines(el: HTMLElement) {
  return SplitText.create(el, { type: 'lines', mask: 'lines', linesClass: 'ln-split', aria: 'auto' });
}

function init() {
  const mm = gsap.matchMedia();

  /* grid lines draw in once */
  gsap.fromTo('.gridlines i', { scaleY: 0 }, { scaleY: 1, transformOrigin: '50% 0', duration: 1.4, ease: 'expo.out', stagger: 0.04 });

  /* hero entrance: one timeline, plays once */
  const heroTitle = $('[data-hero-title]');
  if (heroTitle) {
    const lines = $$('.ln', heroTitle);
    const splits = lines.map((l) => maskLines(l));
    const tl = gsap.timeline({ defaults: { ease: 'expo.out' } });
    splits.forEach((s, i) => tl.from(s.lines, { yPercent: 110, duration: 1.15, stagger: 0.08 }, 0.15 + i * 0.12));
    const sub = $$('.story__sub > *, .manual__head > :not(h1)');
    if (sub.length) tl.from(sub, { y: 24, opacity: 0, duration: 0.9, stagger: 0.08, ease: EASE }, 0.6);
    const wall = $('.bg-wall');
    if (wall) tl.from(wall, { scale: 1.18, opacity: 0, duration: 2.2, ease: 'power2.out' }, 0);
    const stage = desktop() ? $('[data-stage] .tv__screen') : $('.story__stage .tv');
    if (stage) tl.from(stage, { y: 140, opacity: 0, duration: 1.5, ease: 'expo.out', clearProps: 'all' }, 0.5);
  }

  /* headings with line masks, on scroll (once) */
  $$('[data-split]').forEach((el) => {
    const s = maskLines(el);
    gsap.from(s.lines, { yPercent: 110, duration: 1, ease: 'expo.out', stagger: 0.09, scrollTrigger: { trigger: el, start: 'top 85%', once: true } });
  });

  /* steps and option cards */
  const steps = $$('[data-step]');
  if (steps.length) gsap.from(steps, { y: 30, opacity: 0, duration: 0.9, ease: EASE, stagger: 0.1, scrollTrigger: { trigger: steps[0], start: 'top 88%', once: true } });

  /* spec rows draw in */
  $$('[data-rows]').forEach((dl) => {
    if (dl.closest('.chapter') && desktop()) return; // pinned chapters animate their own
    gsap.from(dl.children, { opacity: 0, y: 14, duration: 0.8, ease: EASE, stagger: 0.07, scrollTrigger: { trigger: dl, start: 'top 88%', once: true } });
  });

  /* comparison: the raw column is struck through, row by row */
  $$('[data-row]').forEach((row) => {
    const strike = $('[data-strike]', row)!;
    const werk = $('.sheet-table__werk', row)!;
    const tl = gsap.timeline({ scrollTrigger: { trigger: row, start: 'top 80%', once: true } });
    tl.fromTo(strike, { '--strike': 0 }, { '--strike': 1, duration: 0.9, ease: 'power3.inOut' })
      .from(werk, { opacity: 0, x: -12, duration: 0.8, ease: EASE }, '-=0.35');
  });

  /* plans */
  const plans = $$('[data-plan]');
  if (plans.length) gsap.from(plans, { y: 50, opacity: 0, duration: 1, ease: EASE, stagger: 0.12, scrollTrigger: { trigger: plans[0], start: 'top 85%', once: true } });

  /* closing wordmark grows into place */
  const mark = $('[data-final]');
  if (mark) gsap.fromTo(mark, { scale: 0.62, transformOrigin: '0% 100%' }, { scale: 1, ease: 'none', scrollTrigger: { trigger: mark, start: 'top 95%', end: 'top 35%', scrub: 1 } });

  /* magnetic primary buttons */
  if (matchMedia('(hover: hover)').matches) {
    $$('[data-magnetic]').forEach((b) => {
      const x = gsap.quickTo(b, 'x', { duration: 0.5, ease: 'power3' });
      const y = gsap.quickTo(b, 'y', { duration: 0.5, ease: 'power3' });
      b.addEventListener('pointermove', (e) => {
        const r = b.getBoundingClientRect();
        x((e.clientX - (r.left + r.width / 2)) * 0.22);
        y((e.clientY - (r.top + r.height / 2)) * 0.3);
      });
      b.addEventListener('pointerleave', () => { x(0); y(0); });
    });
  }

  /* features: the manual */
  const links = $$<HTMLAnchorElement>('[data-index-link]');
  if (links.length) {
    $$('[data-group]').forEach((g, i) => {
      ScrollTrigger.create({
        trigger: g, start: 'top 55%', end: 'bottom 55%',
        onToggle: (self) => { if (self.isActive) links.forEach((l, j) => l.classList.toggle('is-on', i === j)); },
      });
      const bg = $('.feat__bg', g);
      if (bg) gsap.fromTo(bg, { yPercent: -5 }, { yPercent: 5, ease: 'none', scrollTrigger: { trigger: g, start: 'top bottom', end: 'bottom top', scrub: 1 } });
      const tv = $('[data-tv]', g);
      if (tv) gsap.fromTo(tv, { y: 90 }, { y: 0, ease: 'none', scrollTrigger: { trigger: g, start: 'top 70%', end: 'center 40%', scrub: 1 } });
    });
    const wall = $('.manual .bg-wall');
    if (wall) gsap.to(wall, { yPercent: -6, xPercent: -3, ease: 'none', scrollTrigger: { trigger: '.manual', start: 'top top', end: 'bottom top', scrub: 1 } });
  }

  /* ---------------------------------------------------------- the story: pinned, Flip between layouts */
  mm.add('(min-width: 1024px)', () => {
    const story = $('[data-story]');
    const pin = $('[data-pin]');
    const stage = $('[data-stage]');
    if (!story || !pin || !stage) return;
    const layouts = (story.dataset.layouts ?? '').split(',');
    const chapters = $$('[data-chapter]', pin);
    const shots = $$<HTMLElement>('.tv__screen > *', stage);
    const bgs = $$<HTMLElement>('[data-bgitem]', pin); // [wall, ...chapter backgrounds]
    const wall = bgs[0];
    const ticks = $$('[data-tick]', pin);
    const steps = layouts.length; // hero + chapters
    let cur = 0;
    let z = 2;

    gsap.set(chapters, { opacity: 0 });
    gsap.set(bgs.slice(1), { opacity: 0 });
    shots.forEach((s, i) => gsap.set(s, { zIndex: i === 0 ? 1 : 0 }));

    /* the wall drifts for as long as the story is pinned */
    gsap.to(wall, { yPercent: -7, xPercent: -3, ease: 'none', scrollTrigger: { trigger: story, start: 'top top', end: 'bottom bottom', scrub: 1 } });

    function show(i: number, prev: number) {
      // layout: Flip the TV
      Flip.killFlipsOf(stage);
      const state = Flip.getState(stage);
      pin!.dataset.layout = layouts[i];
      Flip.from(state, { duration: 1.2, ease: EASE_IO, scale: true });

      // in-app picture
      const shot = shots[i];
      if (shot && i !== prev) {
        gsap.killTweensOf(shot);
        gsap.fromTo(shot, { zIndex: ++z, clipPath: 'inset(100% 0% 0% 0%)' }, { clipPath: 'inset(0% 0% 0% 0%)', duration: 1, ease: EASE_IO });
      }

      // full-bleed background
      const bg = bgs[i];
      if (i === 0) {
        gsap.to(bgs.slice(1), { opacity: 0, duration: 0.9, ease: 'power2.inOut', overwrite: true });
      } else if (bg) {
        gsap.killTweensOf(bg);
        gsap.set(bg, { opacity: 1, zIndex: ++z, clipPath: 'inset(0% 0% 100% 0%)' });
        gsap.to(bg, { clipPath: 'inset(0% 0% 0% 0%)', duration: 1.1, ease: EASE_IO, onComplete: () => { gsap.set(bgs.slice(1).filter((b) => b !== bg), { opacity: 0 }); } });
        const img = $('img', bg);
        if (img) gsap.fromTo(img, { scale: 1.14 }, { scale: 1, duration: 2.6, ease: 'power2.out', overwrite: true });
      }

      // text
      const out = chapters[prev - 1];
      const inn = chapters[i - 1];
      if (out) gsap.to(out, { opacity: 0, y: -24, duration: 0.45, ease: 'power2.in', overwrite: true });
      if (inn) {
        gsap.set(inn, { y: 0 });
        gsap.to(inn, { opacity: 1, duration: 0.01, delay: 0.35, overwrite: true });
        gsap.fromTo($$('.chapter__body > *', inn), { y: 36, opacity: 0 }, { y: 0, opacity: 1, duration: 0.95, ease: 'expo.out', stagger: 0.07, delay: 0.4, overwrite: true });
      }
      gsap.to('[data-hero]', { autoAlpha: i === 0 ? 1 : 0, y: i === 0 ? 0 : -40, duration: 0.6, ease: 'power2.inOut', overwrite: 'auto' });
    }

    const st = ScrollTrigger.create({
      trigger: story, start: 'top top', end: () => `+=${Math.round(innerHeight * (steps - 1))}`,
      pin, anticipatePin: 1,
      onUpdate(self) {
        const p = self.progress * (steps - 1);
        const idx = Math.min(steps - 1, Math.floor(p + 0.55));
        ticks.forEach((t, k) => {
          const local = Math.min(1, Math.max(0, p - k));
          t.classList.toggle('is-on', idx === k + 1);
          t.style.setProperty('--p', String(idx > k + 1 ? 1 : idx === k + 1 ? local : 0));
        });
        if (idx !== cur) { const prev = cur; cur = idx; show(idx, prev); }
      },
    });

    return () => {
      st.kill();
      gsap.set([...chapters, stage, ...shots, ...bgs, '[data-hero]'], { clearProps: 'all' });
      delete pin.dataset.layout;
    };
  });

  /* mobile / tablet: chapters rise */
  mm.add('(max-width: 1023px)', () => {
    $$('.chapter__body').forEach((c) => {
      gsap.from(c.children, { y: 28, opacity: 0, duration: 0.9, ease: EASE, stagger: 0.08, scrollTrigger: { trigger: c, start: 'top 80%', once: true } });
    });
  });

  lightsWatcher();
  addEventListener('load', () => ScrollTrigger.refresh());
}
