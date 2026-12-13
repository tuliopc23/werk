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
