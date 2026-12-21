import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { Flip } from 'gsap/Flip';
import { SplitText } from 'gsap/SplitText';
import Lenis from 'lenis';

gsap.registerPlugin(ScrollTrigger, Flip, SplitText);
gsap.defaults({ ease: 'power3.out', duration: 0.85 });

const $ = <T extends Element = HTMLElement>(
  s: string,
  c: ParentNode = document
) => c.querySelector<T>(s);
const $$ = <T extends Element = HTMLElement>(
  s: string,
  c: ParentNode = document
) => Array.from(c.querySelectorAll<T>(s));

export function initMotion() {
  const root = document.documentElement;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Mobile menu
  const burger = $<HTMLButtonElement>('[data-burger]');
  const sheet = $('[data-sheet]');
  let lenis: Lenis | null = null;

  const setMenu = (open: boolean) => {
    if (!burger || !sheet) return;
    burger.setAttribute('aria-expanded', String(open));
    sheet.hidden = !open;
    if (open) lenis?.stop();
    else lenis?.start();
    document.body.style.overflow = open ? 'hidden' : '';
  };

  burger?.addEventListener('click', () =>
    setMenu(burger.getAttribute('aria-expanded') !== 'true')
  );
  $$('[data-sheet-link]').forEach((a) =>
    a.addEventListener('click', () => setMenu(false))
  );
  addEventListener('keydown', (e) => {
    if (e.key === 'Escape') setMenu(false);
  });
  matchMedia('(min-width: 1081px)').addEventListener('change', (e) => {
    if (e.matches) setMenu(false);
  });

  if (reduced) {
    // Ensure pinned chapter fallback keeps first item visible
    const chapters = $$('.chapter');
    if (chapters[0]) chapters[0].classList.add('is-active');
    return;
  }

  root.classList.add('motion');

  // Lenis synced to GSAP ticker (single smooth-scroll engine)
  lenis = new Lenis({ lerp: 0.09, wheelMultiplier: 0.92, smoothWheel: true });
  lenis.on('scroll', ScrollTrigger.update);
  gsap.ticker.add((t) => lenis!.raf(t * 1000));
  gsap.ticker.lagSmoothing(0);

  // Smooth anchor scrolling
  $$<HTMLAnchorElement>('a[href*="#"]').forEach((a) => {
    a.addEventListener('click', (e) => {
      const url = new URL(a.href, location.href);
      if (
        url.pathname.replace(/\/$/, '') !== location.pathname.replace(/\/$/, '')
      )
        return;
      const target = url.hash
        ? document.getElementById(url.hash.slice(1))
        : null;
      if (!target) return;
      e.preventDefault();
      lenis?.scrollTo(target, { offset: -86, duration: 1.15 });
      history.replaceState(null, '', url.hash);
    });
  });

  // Hero entrance
  const heroTitle = $('[data-hero-title]');
  if (heroTitle) {
    const lines = $$('.ln', heroTitle);
    const tl = gsap.timeline({ defaults: { ease: 'expo.out' } });
    if (lines.length) {
      const splits = lines.map((el) =>
        SplitText.create(el, {
          type: 'lines',
          mask: 'lines',
          linesClass: 'wk-line-mask',
          aria: 'auto',
        })
      );
      splits.forEach((s, i) =>
        tl.from(
          s.lines,
          { yPercent: 112, duration: 1.05, stagger: 0.08 },
          0.06 + i * 0.1
        )
      );
    }
    const heroItems = $$('[data-hero-item]');
    if (heroItems.length) {
      tl.from(
        heroItems,
        {
          y: 24,
          opacity: 0,
          duration: 0.85,
          stagger: 0.08,
          ease: 'power3.out',
        },
        0.25
      );
    }
  }

  // Scroll-revealed headings
  $$('[data-split]').forEach((el) => {
    const s = SplitText.create(el, {
      type: 'lines',
      mask: 'lines',
      linesClass: 'wk-line-mask',
      aria: 'auto',
    });
    gsap.from(s.lines, {
      yPercent: 108,
      duration: 0.95,
      ease: 'expo.out',
      stagger: 0.08,
      scrollTrigger: { trigger: el, start: 'top 86%', once: true },
    });
  });

  // Stagger cards
  $$('[data-stagger]').forEach((group) => {
    const items = Array.from(group.children);
    if (!items.length) return;
    gsap.from(items, {
      y: 28,
      opacity: 0,
      duration: 0.8,
      stagger: 0.08,
      ease: 'power3.out',
      scrollTrigger: { trigger: group, start: 'top 85%', once: true },
    });
  });

  // Comparison strike-through
  $$('[data-compare-row]').forEach((row) => {
    const raw = $('.compare-raw', row);
    const werk = $('.compare-werk', row);
    if (!raw || !werk) return;
    const tl = gsap.timeline({
      scrollTrigger: { trigger: row, start: 'top 84%', once: true },
    });
    tl.fromTo(
      raw,
      { '--strike': 0 },
      { '--strike': 1, duration: 0.75, ease: 'power3.inOut' }
    ).from(
      werk,
      { opacity: 0, x: -10, duration: 0.65, ease: 'power3.out' },
      '-=0.35'
    );
  });

  // Magnetic pills
  if (matchMedia('(hover: hover) and (pointer: fine)').matches) {
    $$('[data-magnetic]').forEach((btn) => {
      const qx = gsap.quickTo(btn, 'x', { duration: 0.4, ease: 'power3.out' });
      const qy = gsap.quickTo(btn, 'y', { duration: 0.4, ease: 'power3.out' });
      btn.addEventListener('pointermove', (e) => {
        const r = btn.getBoundingClientRect();
        qx((e.clientX - (r.left + r.width / 2)) * 0.2);
        qy((e.clientY - (r.top + r.height / 2)) * 0.25);
      });
      btn.addEventListener('pointerleave', () => {
        qx(0);
        qy(0);
      });
    });

    // Subtle custom desktop cursor
    const cursor = $<HTMLElement>('[data-cursor]');
    const label = cursor ? $('span', cursor) : null;
    if (cursor) {
      const cx = gsap.quickTo(cursor, 'left', {
        duration: 0.28,
        ease: 'power3.out',
      });
      const cy = gsap.quickTo(cursor, 'top', {
        duration: 0.28,
        ease: 'power3.out',
      });
      addEventListener('pointermove', (e) => {
        cursor.classList.add('is-active');
        cx(e.clientX);
        cy(e.clientY);
      });
      document.addEventListener('pointerleave', () =>
        cursor.classList.remove('is-active')
      );
      $$('[data-cursor-label]').forEach((el) => {
        el.addEventListener('pointerenter', () => {
          cursor.classList.add('is-label');
          if (label)
            label.textContent = el.getAttribute('data-cursor-label') ?? '';
        });
        el.addEventListener('pointerleave', () => {
          cursor.classList.remove('is-label');
          if (label) label.textContent = '';
        });
      });
    }
  }

  // Responsive GSAP setups
  const mm = gsap.matchMedia();

  // Pinned Flip story stage on desktop
  mm.add('(min-width: 1024px)', () => {
    const story = $('[data-story]');
    const pin = $('[data-pin]');
    const stage = $('[data-stage]');
    if (!story || !pin || !stage) return;

    const chapters = $$('[data-chapter]', pin);
    const shots = $$<HTMLElement>('.device__screen > .device__shot', stage);
    const bgs = $$<HTMLElement>('[data-story-bg]', pin);
    const ticks = $$<HTMLElement>('[data-tick]', pin);
    const layouts = (story.dataset.layouts ?? '').split(',');
    const count = chapters.length;
    if (!count) return;

    let current = 0;
    let z = 2;
    chapters.forEach((c, i) => c.classList.toggle('is-active', i === 0));
    shots.forEach((s, i) =>
      gsap.set(s, { zIndex: i === 0 ? 1 : 0, opacity: i === 0 ? 1 : 0 })
    );
    bgs.forEach((b, i) => gsap.set(b, { opacity: i === 0 ? 1 : 0 }));

    function show(idx: number, prev: number) {
      Flip.killFlipsOf(stage);
      const state = Flip.getState(stage);
      pin!.dataset.layout = layouts[idx] ?? 'right';
      Flip.from(state, { duration: 0.9, ease: 'power3.inOut', scale: true });

      chapters.forEach((c, i) => c.classList.toggle('is-active', i === idx));
      const inn = chapters[idx];
      if (inn) {
        gsap.fromTo(
          inn.querySelectorAll('.chapter__content > *'),
          { y: 20, opacity: 0 },
          {
            y: 0,
            opacity: 1,
            duration: 0.7,
            stagger: 0.06,
            ease: 'power3.out',
            overwrite: true,
          }
        );
      }

      const shot = shots[idx];
      if (shot && idx !== prev) {
        gsap.killTweensOf(shot);
        gsap.set(shot, {
          opacity: 1,
          zIndex: ++z,
          clipPath: 'inset(100% 0% 0% 0%)',
        });
        gsap.to(shot, {
          clipPath: 'inset(0% 0% 0% 0%)',
          duration: 0.8,
          ease: 'power3.inOut',
        });
      }

      const bg = bgs[idx];
      if (bg && idx !== prev) {
        gsap.set(bg, { zIndex: ++z, opacity: 0 });
        gsap.to(bg, { opacity: 1, duration: 0.85, ease: 'power2.out' });
      }
    }

    const st = ScrollTrigger.create({
      trigger: story,
      start: 'top top',
      end: () => `+=${Math.round(innerHeight * Math.max(1, count - 0.35))}`,
      pin,
      anticipatePin: 1,
      onUpdate(self) {
        const p = self.progress * (count - 1);
        const idx = Math.min(count - 1, Math.round(p));
        ticks.forEach((t, k) => {
          const fill =
            k < idx
              ? 1
              : k === idx
                ? Math.min(1, Math.max(0.2, p - k + 0.5))
                : 0;
          t.classList.toggle('is-on', k === idx);
          t.style.setProperty('--p', String(fill));
        });
        if (idx !== current) {
          const prev = current;
          current = idx;
          show(idx, prev);
        }
      },
    });

    const onTickClick = (e: Event) => {
      const btn = e.currentTarget as HTMLButtonElement;
      const targetIdx = Number(btn.dataset.tickIndex ?? 0);
      if (count <= 1) return;
      const progress = targetIdx / (count - 1);
      const y = st.start + (st.end - st.start) * progress;
      lenis?.scrollTo(y, { duration: 0.9 });
    };
    ticks.forEach((t) => t.addEventListener('click', onTickClick));

    return () => {
      ticks.forEach((t) => t.removeEventListener('click', onTickClick));
      st.kill();
      gsap.set([...chapters, stage, ...shots, ...bgs], { clearProps: 'all' });
    };
  });

  // Horizontal Native-Craft showcase (containerAnimation pattern, ease: 'none')
  mm.add('(min-width: 1024px)', () => {
    const section = $('[data-htrack]');
    const rail = $('[data-htrack-rail]');
    if (!section || !rail) return;

    const getScrollAmount = () =>
      Math.max(0, rail.scrollWidth - innerWidth + 64);
    const tween = gsap.to(rail, {
      x: () => -getScrollAmount(),
      ease: 'none',
      scrollTrigger: {
        trigger: section,
        start: 'top top',
        end: () => `+=${getScrollAmount() + 260}`,
        pin: true,
        scrub: 0.9,
        anticipatePin: 1,
        invalidateOnRefresh: true,
      },
    });

    return () => {
      tween.scrollTrigger?.kill();
      tween.kill();
    };
  });

  // Closing wordmark gentle scale
  const closingMark = $('[data-closing-mark]');
  if (closingMark) {
    gsap.fromTo(
      closingMark,
      { scale: 0.78, transformOrigin: '0% 100%' },
      {
        scale: 1,
        ease: 'none',
        scrollTrigger: {
          trigger: closingMark,
          start: 'top 92%',
          end: 'top 40%',
          scrub: 0.9,
        },
      }
    );
  }

  addEventListener('load', () => ScrollTrigger.refresh());
}
