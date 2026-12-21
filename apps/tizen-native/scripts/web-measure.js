// Run with `node scripts/web-ref.mjs eval "$(cat scripts/web-measure.js)"`:
// every visible text, image and painted box with its place and style.
(() => {
  const out = [];
  const r = (n) => Math.round(n * 10) / 10;
  for (const el of document.body.querySelectorAll('*')) {
    const box = el.getBoundingClientRect();
    if (!box.width || !box.height || box.bottom < 0 || box.top > innerHeight || box.left > innerWidth) continue;
    const s = getComputedStyle(el);
    if (s.visibility === 'hidden' || s.opacity === '0') continue;
    const text = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
    const painted = s.backgroundColor !== 'rgba(0, 0, 0, 0)' || s.backgroundImage !== 'none' || s.boxShadow !== 'none' || parseFloat(s.borderTopWidth) > 0 || s.backdropFilter !== 'none';
    const media = el.tagName === 'IMG' || el.tagName === 'svg';
    if (!text && !painted && !media) continue;
    const line = [`${el.tagName.toLowerCase()} [${r(box.x)},${r(box.y)} ${r(box.width)}x${r(box.height)}]`];
    if (text) line.push(`"${text.slice(0, 40)}" ${s.fontFamily.split(',')[0]} ${s.fontSize}/${s.lineHeight} w${s.fontWeight} ${s.color}${s.letterSpacing !== 'normal' ? ' ls ' + s.letterSpacing : ''}`);
    if (painted) {
      if (s.backgroundColor !== 'rgba(0, 0, 0, 0)') line.push(`bg ${s.backgroundColor}`);
      if (s.backgroundImage !== 'none') line.push(`img ${s.backgroundImage.slice(0, 220)}`);
      if (s.boxShadow !== 'none') line.push(`shadow ${s.boxShadow.slice(0, 160)}`);
      if (parseFloat(s.borderTopWidth) > 0) line.push(`border ${s.borderTopWidth} ${s.borderTopColor}`);
      if (s.backdropFilter !== 'none') line.push(`backdrop ${s.backdropFilter}`);
    }
    if (s.borderRadius !== '0px') line.push(`radius ${s.borderRadius}`);
    if (s.maskImage && s.maskImage !== 'none') line.push(`mask ${s.maskImage.slice(0, 200)}`);
    if (s.opacity !== '1') line.push(`opacity ${s.opacity}`);
    out.push(line.join(' | '));
  }
  return out.join('\n');
})()
