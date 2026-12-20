const assert = require('node:assert');
const tv = require('./postcss-tv.cjs');
assert.equal(tv.resolveMaths('clamp(2.75rem, 6.4vw, 7rem)'), '112px');
assert.equal(tv.resolveMaths('clamp(min(18rem,82vw),24vw,29rem)'), '460.8px');
assert.equal(
  tv.resolveMaths('max(1.25rem, env(safe-area-inset-right))'),
  'max(1.25rem, env(safe-area-inset-right))'
);
assert.equal(tv.resolveMaths('minmax(10rem, 1fr)'), 'minmax(10rem, 1fr)');
assert.deepEqual(tv.expandIs('html :is(.a, .b) p'), ['html .a p', 'html .b p']);
assert.deepEqual(tv.expandIs('.x:is(button)'), ['button.x']);
assert.deepEqual(tv.expandIs('.g:where(.p .q)'), ['.p .q.g']);
assert.equal(
  tv.resolveMaths('calc(min(85vh, var(--h)) + 1px)'),
  'calc(var(--h) + 1px)'
);
assert.equal(tv.resolveMaths('max(.5rem, min(var(--x), 3rem))'), '8px');
assert.deepEqual(tv.expandIs('input:where([type=text]):focus'), [
  '[type=text]:focus',
]);
console.log('ok');
assert.equal(tv.flattenNot('a:not(.x, .y)'), 'a:not(.x):not(.y)');
assert.equal(
  tv.flattenNot('.e:not(:is(:lang(ar),:lang(he)))'),
  '.e:not(:lang(ar)):not(:lang(he))'
);
const postcss = require('postcss');
const css = postcss([tv()])
  .process('.a{margin-inline-start:1rem}.b{padding-inline:2px 4px}', {
    from: undefined,
  })
  .css.replace(/\s+/g, '');
assert.ok(
  css.includes('.a{margin-left:1rem}') &&
    css.includes('[dir="rtl"].a{margin-left:0;margin-right:1rem}'),
  css
);
assert.ok(css.includes('.b{padding-left:2px;padding-right:4px}'), css);
const sized = postcss([tv()])
  .process('.a{width:clamp(1rem,10vw,20rem)}', { from: undefined })
  .css.replace(/\s+/g, '');
assert.ok(
  sized.includes('.a{width:192px}@media(max-width:1280px){.a{width:128px}}'),
  sized
);
console.log('logical ok');

// Escaped class names keep their `:focus-visible` text; the pseudo-class still
// becomes `:focus`, so the player's focus fills are not lost.
const escaped = postcss([tv()])
  .process(
    '.\\[a\\:focus-visible\\]\\:x:focus-visible{color:red}.y:focus-visible{color:blue}',
    { from: undefined }
  )
  .css.replace(/\s+/g, '');
assert.ok(
  escaped.includes('.\\[a\\:focus-visible\\]\\:x:focus{color:red}') &&
    escaped.includes('.y:focus{color:blue}'),
  escaped
);

// `min(100%, 24rem)` keeps its fixed bound; `overflow: clip` becomes hidden.
const bounded = postcss([tv()])
  .process('.a{max-width:min(100%,24rem);overflow:clip;overflow-x:clip}', {
    from: undefined,
  })
  .css.replace(/\s+/g, '');
assert.ok(
  bounded.includes('.a{max-width:384px;overflow:hidden;overflow-x:hidden}'),
  bounded
);

// A `:has()` nested in `:not()` has no TV use, so its rule is dropped.
const dropped = postcss([tv()])
  .process('html:not(:has(.x)) .win{display:none}.keep{color:red}', {
    from: undefined,
  })
  .css.replace(/\s+/g, '');
assert.ok(!dropped.includes('.win') && dropped.includes('.keep{color:red}'), dropped);
console.log('focus, min and clip ok');

// Flex gap with a known direction class becomes sibling margins at build
// time, marked so compat.js does not space the same container twice. The
// gap declaration stays for grid containers.
const gapped = postcss([tv()])
  .process(
    '.flex-row{display:flex}.flex-col{display:flex;flex-direction:column}' +
      '.gap-4{gap:1rem}.gap-x-2{column-gap:.5rem}.grid{display:grid}',
    { from: undefined }
  )
  .css.replace(/\s+/g, '');
assert.ok(
  gapped.includes('.gap-4{gap:1rem}') &&
    gapped.includes('.gap-4.flex-row{--werk-gap:1}') &&
    gapped.includes('.gap-4.flex-row:not(.flex-wrap)>*+*{margin-left:1rem}') &&
    gapped.includes('[dir="rtl"].gap-4.flex-row:not(.flex-wrap)>*+*{margin-left:0;margin-right:1rem}') &&
    gapped.includes('.gap-4.flex-col:not(.flex-wrap)>*+*{margin-top:1rem}') &&
    gapped.includes('.gap-4.flex-row.flex-wrap>*{margin-right:1rem;margin-bottom:1rem}') &&
    gapped.includes('.gap-x-2.flex-col{--werk-gap:1}') &&
    !gapped.includes('.gap-x-2.flex-col:not(.flex-wrap)'),
  gapped
);
console.log('flex gap ok');

// Phone-only media rules can never match at the TV's 1280 layout width.
const phoned = postcss([tv()])
  .process(
    '@media (max-width: 639px){.phone{color:red}}' +
      '@media (min-width: 1024px){.wide{color:blue}}' +
      '@media (max-width: 639px), (min-width: 1400px){.either{color:green}}',
    { from: undefined }
  )
  .css.replace(/\s+/g, '');
assert.ok(
  !phoned.includes('.phone') &&
    phoned.includes('.wide{color:blue}') &&
    phoned.includes('.either{color:green}'),
  phoned
);
console.log('phone media ok');
