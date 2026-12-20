// Rewrites the built CSS for Chromium 68/69 TVs (webOS 5, Tizen 5.5). A TV app's
// screen is 1920x1080 on Tizen and 1280x720 on webOS, so viewport maths resolves
// to pixels for the first, with a media query for the second.
const selectorParser = require('postcss-selector-parser');

const units = (w, h) => ({
  px: 1,
  rem: 16,
  vw: w / 100,
  vh: h / 100,
  dvh: h / 100,
  svh: h / 100,
  lvh: h / 100,
  dvw: w / 100,
});
const FULL = units(1920, 1080);
const SMALL = units(1280, 720);
let UNITS = FULL;

// A number in px for plain arithmetic over known units, or null.
function evaluate(expr) {
  const js = expr
    .replace(/calc\(/g, '(')
    .replace(
      /(\d*\.?\d+)(px|rem|dvh|svh|lvh|dvw|vw|vh)\b/g,
      (_, n, u) => `(${n * UNITS[u]})`
    );
  if (!/^[\d\s.+\-*/(),]+$/.test(js.replace(/\b(min|max)\(/g, '(')))
    return null;
  try {
    const value = Function(
      'min',
      'max',
      `"use strict";return (${js})`
    )(Math.min, Math.max);
    return Number.isFinite(value) ? value : null;
  } catch {
    return null;
  }
}

function closing(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')' && --depth === 0) return i;
  }
  return -1;
}

function split(text) {
  const parts = [];
  let depth = 0;
  let from = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')') depth--;
    else if (text[i] === ',' && !depth) {
      parts.push(text.slice(from, i));
      from = i + 1;
    }
  }
  parts.push(text.slice(from));
  return parts.map((p) => p.trim());
}

// A TV has no notches: `env()` is its fallback, or nothing.
function dropEnv(value) {
  let out = value;
  let at;
  while ((at = out.indexOf('env(')) >= 0) {
    const end = closing(out, at + 3);
    if (end < 0) break;
    const [, fallback = '0px'] = split(out.slice(at + 4, end));
    out = out.slice(0, at) + fallback + out.slice(end + 1);
  }
  return out;
}

const resolveMaths = (value) => {
  const re = /(?<![\w-])(clamp|min|max)\(/g;
  let out = value;
  let match;
  re.lastIndex = 0;
  while ((match = re.exec(out))) {
    const open = match.index + match[1].length;
    const end = closing(out, open);
    if (end < 0) break;
    const args = split(out.slice(open + 1, end)).map((a) =>
      evaluate(resolveMaths(a))
    );
    if (args.some((a) => a === null)) {
      // A live variable can't be resolved here: `min()` keeps the variable and
      // `max()` the fixed floor, which on a TV are the values that win.
      const parts = split(out.slice(open + 1, end));
      const vars = args.findIndex(
        (a, i) => a === null && parts[i].includes('var(')
      );
      const fixed = args.findIndex((a) => a !== null);
      if (match[1] === 'clamp') continue;
      if (vars < 0) {
        // `min(100%, 24rem)`: the percentage can't be resolved here, so the fixed
        // bound stands in for it (a max-width ceiling on the TV).
        if (match[1] !== 'min' || fixed < 0) continue;
        out = `${out.slice(0, match.index)}${args[fixed]}px${out.slice(end + 1)}`;
        re.lastIndex = match.index;
        continue;
      }
      const pick =
        match[1] === 'min' ? parts[vars] : parts[fixed >= 0 ? fixed : 0];
      const value =
        fixed >= 0 && match[1] === 'max' ? `${args[fixed]}px` : pick;
      out = out.slice(0, match.index) + value + out.slice(end + 1);
      re.lastIndex = match.index;
      continue;
    }
    const [name] = [match[1]];
    const px =
      name === 'clamp'
        ? Math.max(args[0], Math.min(args[1], args[2]))
        : Math[name](...args);
    out =
      out.slice(0, match.index) +
      `${Math.round(px * 100) / 100}px` +
      out.slice(end + 1);
    re.lastIndex = match.index;
  }
  return out;
};

// `a :is(b, c) d` → `a b d, a c d`. Compound arguments join the compound they're in.
function expandIs(selector) {
  const match = /:(is|where|-webkit-any|-moz-any)\(/.exec(selector);
  if (!match) return [selector];
  const open = match.index + match[0].length - 1;
  const end = closing(selector, open);
  const before = selector.slice(0, match.index);
  const after = selector.slice(end + 1);
  return split(selector.slice(open + 1, end)).flatMap((option) => {
    let joined;
    // The form reset's `input:where([type=x])` weighs nothing beyond `input`, so
    // utilities override it. `[type=x]` alone ties with a class, and they come later.
    if (
      match[1] === 'where' &&
      /(^|[ >+~])input$/.test(before) &&
      /^\[type=[^\]]*\]$/.test(option)
    )
      return expandIs(before.slice(0, -'input'.length) + option + after);
    const complex = /[ >+~]/.test(option.replace(/\([^)]*\)|\[[^\]]*\]/g, ''));
    if (!complex) {
      // A type selector must lead its compound.
      const type = /^[a-zA-Z][\w-]*/.exec(option);
      if (type && before && !/[ >+~]$/.test(before)) {
        const start =
          Math.max(
            before.lastIndexOf(' '),
            before.lastIndexOf('>'),
            before.lastIndexOf('+'),
            before.lastIndexOf('~')
          ) + 1;
        joined =
          before.slice(0, start) +
          type[0] +
          before.slice(start) +
          option.slice(type[0].length) +
          after;
      } else joined = before + option + after;
    } else {
      // `x:is(.a .b)` means x that is also a .b inside .a.
      const compoundStart =
        Math.max(
          before.lastIndexOf(' '),
          before.lastIndexOf('>'),
          before.lastIndexOf('+'),
          before.lastIndexOf('~')
        ) + 1;
      const compound = before.slice(compoundStart);
      joined = before.slice(0, compoundStart) + option + compound + after;
    }
    return expandIs(joined);
  });
}

// `:not(a, b)` and `:not(:is(a, b))` → `:not(a):not(b)`.
function flattenNot(selector) {
  let out = selector;
  let from = 0;
  let at;
  while ((at = out.indexOf(':not(', from)) >= 0) {
    const open = at + 4;
    const end = closing(out, open);
    let inner = out.slice(open + 1, end).trim();
    const wrapped = /^:(is|where|-webkit-any)\(/.exec(inner);
    if (wrapped && closing(inner, wrapped[0].length - 1) === inner.length - 1)
      inner = inner.slice(wrapped[0].length, -1);
    const parts = split(inner)
      .map((part) => `:not(${part})`)
      .join('');
    out = out.slice(0, at) + parts + out.slice(end + 1);
    from = at + parts.length;
  }
  return out;
}

// Logical properties as [left-to-right, right-to-left] physical ones.
const SIDE = { start: ['left', 'right'], end: ['right', 'left'] };
const CORNER = {
  'start-start': ['top-left', 'top-right'],
  'start-end': ['top-right', 'top-left'],
  'end-start': ['bottom-left', 'bottom-right'],
  'end-end': ['bottom-right', 'bottom-left'],
};
function physical(prop) {
  let m;
  if ((m = /^(margin|padding)-inline-(start|end)$/.exec(prop)))
    return SIDE[m[2]].map((side) => `${m[1]}-${side}`);
  if ((m = /^border-inline-(start|end)(-width|-color|-style)?$/.exec(prop)))
    return SIDE[m[1]].map((side) => `border-${side}${m[2] || ''}`);
  if ((m = /^inset-inline-(start|end)$/.exec(prop))) return SIDE[m[1]];
  if ((m = /^border-(start|end)-(start|end)-radius$/.exec(prop)))
    return CORNER[`${m[1]}-${m[2]}`].map((c) => `border-${c}-radius`);
  return null;
}

// What undoes a left-to-right declaration where the other side takes over.
const unsetValue = (prop) =>
  /^(left|right)$/.test(prop) ? 'auto' : /color|style/.test(prop) ? null : '0';

const rtlSelector = (s) =>
  /^html(?![\w-])/.test(s)
    ? s.replace(/^html/, 'html[dir="rtl"]')
    : `[dir="rtl"] ${s}`;

function lowerLogical(rule) {
  const overrides = [];
  rule.each((decl) => {
    if (decl.type !== 'decl') return;
    let m;
    if (
      (m =
        /^(margin|padding)-(inline|block)$|^inset-(inline|block)$|^border-(inline)(-width|-color|-style)?$/.exec(
          decl.prop
        ))
    ) {
      const inline = /inline/.test(decl.prop);
      const values = postcssSpace(decl.value);
      const sides = inline ? ['left', 'right'] : ['top', 'bottom'];
      const name = (side) =>
        m[1] ? `${m[1]}-${side}` : m[3] ? side : `border-${side}${m[5] || ''}`;
      const whole = /^border-inline$/.test(decl.prop);
      sides.forEach((side, i) =>
        decl.cloneBefore({
          prop: name(side),
          value: whole ? decl.value : values[i] || values[0],
        })
      );
      decl.remove();
      return;
    }
    const pair = physical(decl.prop);
    if (!pair) return;
    const [ltr, rtl] = pair;
    const unset = unsetValue(ltr);
    if (unset !== null)
      overrides.push({ prop: ltr, value: unset, important: decl.important });
    overrides.push({ prop: rtl, value: decl.value, important: decl.important });
    decl.prop = ltr;
  });
  if (!overrides.length || /dir=.?rtl/.test(rule.selector)) return;
  const clone = rule.clone({ nodes: [] });
  clone.selectors = rule.selectors.map(rtlSelector);
  // Both declared (start and end): the value wins over the unset.
  const last = new Map();
  for (const o of overrides)
    if (!last.has(o.prop) || (o.value !== '0' && o.value !== 'auto'))
      last.set(o.prop, o);
  last.forEach((o) => clone.append(o));
  rule.after(clone);
}

// Splits a value on spaces outside brackets.
function postcssSpace(value) {
  const out = [];
  let depth = 0;
  let word = '';
  for (const c of value.trim()) {
    if (c === '(') depth++;
    if (c === ')') depth--;
    if (/\s/.test(c) && !depth) {
      if (word) out.push(word);
      word = '';
    } else word += c;
  }
  if (word) out.push(word);
  return out;
}

module.exports = () => ({
  postcssPlugin: 'werk-tv',
  OnceExit(root, { postcss }) {
    // Legacy TVs lay out at 1280 wide, so a media query that only matches
    // below that (phones, the score-row rules among them) can never apply
    // here. Dropping it also drops its `:has()` rules from compat.js's work.
    const phoneOnly = [];
    root.walkAtRules('media', (at) => {
      const parts = split(at.params);
      if (
        parts.length &&
        parts.every((part) => {
          const max = /max-width:\s*(\d+(?:\.\d+)?)px/.exec(part);
          return max && parseFloat(max[1]) < 1280;
        })
      )
        phoneOnly.push(at);
    });
    phoneOnly.forEach((at) => at.remove());
    const has = new Map();
    // `overflow: clip` is Chrome 90; `hidden` clips the same on a TV.
    root.walkDecls(/^overflow(-[xy])?$/, (decl) => {
      if (decl.value.trim() === 'clip') decl.value = 'hidden';
    });
    root.walkRules((rule) => {
      if (rule.parent.type === 'atrule' && /keyframes$/.test(rule.parent.name))
        return;
      // `:has()` nested in `:not()` (desktop window buttons) can't be emulated
      // by the attribute scheme and has no TV use, so the rule is dropped.
      let selectors = rule.selectors
        .filter((s) => !/:not\(\s*:has\(/.test(s))
        .flatMap((s) =>
          expandIs(flattenNot(s.replace(/(?<!\\):focus-visible/g, ':focus')))
        );
      if (selectors.length === 0) {
        rule.remove();
        return;
      }
      // `A:has(B) C` → `A[data-werk-has~="hN"] C`; compat.js sets the attribute.
      selectors = selectors.map((selector) => {
        let at;
        while ((at = selector.indexOf(':has(')) >= 0) {
          const open = at + 4;
          const end = closing(selector, open);
          const base =
            selector.slice(0, at).replace(/\[data-werk-has[^\]]*\]/g, '') ||
            '*';
          const inner = expandIs(selector.slice(open + 1, end)).join(',');
          const key = `${base}|${inner}`;
          if (!has.has(key)) has.set(key, `h${has.size}`);
          selector = `${selector.slice(0, at)}[data-werk-has~="${has.get(key)}"]${selector.slice(end + 1)}`;
        }
        return selector;
      });
      rule.selectors = [...new Set(selectors)];
    });
    const rules = [];
    root.walkRules((rule) => {
      if (!(
        rule.parent.type === 'atrule' && /keyframes$/.test(rule.parent.name)
      ))
        rules.push(rule);
    });
    rules.forEach(lowerLogical);
    const smaller = new Map();
    root.walkDecls((decl) => {
      // Opacity clamps to 0..1 by itself.
      const fade =
        decl.prop === 'opacity' &&
        /^clamp\(\s*0\s*,(.*),\s*1\s*\)$/.exec(decl.value);
      if (fade) decl.value = `calc(${fade[1]})`;
      if (decl.value.includes('env(')) decl.value = dropEnv(decl.value);
      if (/(clamp|min|max)\(/.test(decl.value)) {
        const source = decl.value;
        decl.value = resolveMaths(source);
        UNITS = SMALL;
        const small = resolveMaths(source);
        UNITS = FULL;
        const rule = decl.parent;
        if (
          small !== decl.value &&
          rule.type === 'rule' &&
          !/keyframes$/.test(rule.parent.name || '')
        ) {
          if (!smaller.has(rule)) smaller.set(rule, []);
          smaller
            .get(rule)
            .push({ prop: decl.prop, value: small, important: decl.important });
        }
      }
      decl.value = decl.value
        .replace(/(\d)(dvh|svh|lvh)\b/g, '$1vh')
        .replace(/(\d)dvw\b/g, '$1vw');
      if (decl.prop === 'aspect-ratio') {
        const [w, h = '1'] = decl.value.split('/').map((v) => v.trim());
        const ratio = parseFloat(w) / parseFloat(h);
        if (ratio)
          decl.cloneBefore({ prop: '--werk-ar', value: String(ratio) });
      }
    });
    smaller.forEach((decls, rule) => {
      const clone = rule.clone({ nodes: [] });
      decls.forEach((d) => clone.append(d));
      rule.after(
        postcss.atRule({
          name: 'media',
          params: '(max-width: 1280px)',
          nodes: [clone],
        })
      );
    });
    // Flex `gap` is Chrome 84. Where the direction is a class of its own
    // (Tailwind), the spacing is known at build time: sibling margins from
    // compound selectors, and a `--werk-gap` marker so compat.js leaves
    // those containers to CSS. The `gap` declaration stays for grids,
    // which this engine lays out itself, and for containers whose
    // direction class no rule here names.
    // [direction class, axis, LTR margin, RTL margin]. Physical on purpose:
    // logical properties would be lowered downstream into `:is(:lang())`
    // selectors this engine cannot parse.
    const DIRECTIONS = [
      ['flex-row', 'inline', 'margin-left', 'margin-right'],
      ['flex-row-reverse', 'inline', 'margin-right', 'margin-left'],
      ['flex-col', 'block', 'margin-top', null],
      ['flex-col-reverse', 'block', 'margin-bottom', null],
    ];
    const present = new Set();
    root.walkRules((rule) => {
      for (const selector of rule.selectors || [])
        if (/^\.[\w-]+$/.test(selector)) present.add(selector.slice(1));
    });
    const gapRules = [];
    root.walkRules((rule) => {
      if (rule.parent.type === 'atrule' && /keyframes$/.test(rule.parent.name))
        return;
      const selectors = (rule.selectors || []).filter(
        (s) =>
          /^\.[\w\\:\[\]\/.%-]+$/.test(s) &&
          /(gap|gap-x|gap-y)-/.test(s)
      );
      if (!selectors.length) return;
      let row = null;
      let col = null;
      let bad = false;
      rule.walkDecls((decl) => {
        if (decl.important) bad = true;
        if (decl.prop === 'gap') {
          const parts = postcssSpace(decl.value);
          row = parts[0] ?? null;
          col = parts[1] ?? parts[0] ?? null;
        } else if (decl.prop === 'row-gap') row = decl.value.trim();
        else if (decl.prop === 'column-gap') col = decl.value.trim();
      });
      if (bad || (!row && !col)) return;
      if (row === 'normal') row = null;
      if (col === 'normal') col = null;
      if (!row && !col) return;
      gapRules.push({ rule, selectors, row, col });
    });
    for (const { rule, selectors, row, col } of gapRules) {
      const made = [];
      const add = (selector, decls) => {
        if (!decls.length) return;
        made.push(
          postcss.rule({
            selector,
            nodes: decls.map(([prop, value]) =>
              postcss.decl({ prop, value })
            ),
          })
        );
      };
      for (const selector of selectors) {
        for (const [cls, axis, prop, rtlProp] of DIRECTIONS) {
          if (!present.has(cls)) continue;
          const along = axis === 'inline' ? col : row;
          add(`${selector}.${cls}`, [['--werk-gap', '1']]);
          if (along) {
            add(`${selector}.${cls}:not(.flex-wrap)>*+*`, [[prop, along]]);
            if (rtlProp)
              add(`[dir="rtl"] ${selector}.${cls}:not(.flex-wrap)>*+*`, [
                [prop, '0'],
                [rtlProp, along],
              ]);
          }
          // Wrapped rows take a margin on every item and a negative one on
          // the container, as compat.js did at runtime. The trailing side
          // is the axis end in the writing direction.
          const trail = axis === 'inline' ? rtlProp : 'margin-right';
          const trailRtl = axis === 'inline' ? prop : 'margin-left';
          const block = 'margin-bottom';
          add(
            `${selector}.${cls}.flex-wrap>*`,
            [
              [trail, col],
              [block, row],
            ].filter(([, v]) => v)
          );
          if (trailRtl && col)
            add(`[dir="rtl"] ${selector}.${cls}.flex-wrap>*`, [
              [trailRtl, col],
              [trail, '0'],
            ]);
          add(
            `${selector}.${cls}.flex-wrap`,
            [
              [trail, col && `calc(${col} * -1)`],
              [block, row && `calc(${row} * -1)`],
            ].filter(([, v]) => v)
          );
          if (trailRtl && col)
            add(`[dir="rtl"] ${selector}.${cls}.flex-wrap`, [
              [trailRtl, `calc(${col} * -1)`],
              [trail, '0'],
            ]);
        }
      }
      for (const node of made.reverse()) rule.after(node);
    }
    if (!root.first) return;
    // Not inherited: every element starts from nothing.
    root.prepend(
      postcss.rule({
        selector: '*',
        nodes: [postcss.decl({ prop: '--werk-ar', value: 'initial' })],
      })
    );
    if (has.size) {
      const list = [...has].map(([key, id]) => `${id}|${key}`).join(';;');
      root.append(
        postcss.rule({
          selector: ':root',
          nodes: [
            postcss.decl({
              prop: '--werk-has',
              value: `'${encodeURIComponent(list).replace(/'/g, '%27')}'`,
            }),
          ],
        })
      );
    }
  },
});
module.exports.postcss = true;
module.exports.resolveMaths = resolveMaths;
module.exports.expandIs = expandIs;
module.exports.flattenNot = flattenNot;
