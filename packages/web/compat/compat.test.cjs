// Runs the real compat.js against a stub DOM, as the legacy TV build ships it.
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, 'compat.js'), 'utf8');

/**
 * Loads compat.js into a sandbox. `focusVisible` says whether the engine knows
 * `:focus-visible`; `hasThrows` makes the engine reject `:has()` like Chromium 69.
 */
function load({ focusVisible, hasThrows = false }) {
  const seen = [];
  const Element = function () {};
  const check = (selector) => {
    if (hasThrows && String(selector).includes(':has('))
      throw new SyntaxError(`'${selector}' is not a valid selector`);
  };
  Element.prototype.matches = function (selector) {
    seen.push(['matches', selector]);
    check(selector);
    return true;
  };
  Element.prototype.closest = function (selector) {
    seen.push(['closest', selector]);
    check(selector);
    return null;
  };
  Element.prototype.querySelector = function (selector) {
    seen.push(['querySelector', selector]);
    check(selector);
    return null;
  };
  Element.prototype.querySelectorAll = function (selector) {
    seen.push(['querySelectorAll', selector]);
    check(selector);
    return ['found'];
  };
  const sandbox = {
    Blob: function () {},
    Element,
    Intl,
    crypto: { randomUUID: () => 'x' },
    document: {
      body: null,
      addEventListener() {},
      querySelector(selector) {
        if (!focusVisible && selector.includes(':focus-visible'))
          throw new SyntaxError(`'${selector}' is not a valid selector`);
        return null;
      },
    },
  };
  sandbox.window = sandbox;
  const original = Element.prototype.matches;
  vm.createContext(sandbox);
  vm.runInContext(source, sandbox);
  return {
    el: new Element(),
    seen,
    original,
    current: Element.prototype.matches,
    sandbox,
  };
}

// Chromium 68/69: the selector throws, so it is read as `:focus`.
{
  const { el, seen } = load({ focusVisible: false });

  assert.equal(el.matches(':focus-visible'), true);
  assert.equal(el.matches('.card:focus-visible, .row'), true);
  assert.equal(el.matches('.plain'), true);
  assert.equal(el.closest(':focus-visible'), null);

  assert.deepEqual(seen, [
    ['matches', ':focus'],
    ['matches', '.card:focus, .row'],
    ['matches', '.plain'],
    ['closest', ':focus'],
  ]);
}

// Escaped class names that contain the text are not pseudo-classes: when the
// engine has `:focus-visible`, nothing is rewritten.
{
  const { el, seen } = load({ focusVisible: true });
  el.matches(':focus-visible');
  el.matches('.\\[x\\:focus-visible\\]');
  assert.deepEqual(seen, [
    ['matches', ':focus-visible'],
    ['matches', '.\\[x\\:focus-visible\\]'],
  ]);
}

// A selector the engine cannot parse is answered as "no match" and noted.
{
  const { el, sandbox } = load({ focusVisible: true, hasThrows: true });
  assert.equal(el.matches('a:has(b)'), false);
  assert.equal(el.closest('a:has(b)'), null);
  assert.equal(el.querySelector('a:has(b)'), null);
  assert.deepEqual(el.querySelectorAll('a:has(b)'), []);
  assert.equal(sandbox.__werkCompatErrors.length, 4);
  assert.match(sandbox.__werkCompatErrors[0], /^matches a:has\(b\): /);
}

// A selector that works passes straight through, untouched.
{
  const { el, seen, sandbox } = load({ focusVisible: true });
  assert.equal(el.matches('.ok'), true);
  assert.deepEqual(seen, [['matches', '.ok']]);
  assert.equal(sandbox.__werkCompatErrors.length, 0);
}

// `Intl.RelativeTimeFormat` on engines without it: the strings the app shows.
{
  const { sandbox } = load({ focusVisible: true });
  const Rtf = sandbox.Intl.RelativeTimeFormat;
  assert.equal(typeof Rtf, 'function');
  const short = new Rtf('en', { style: 'short' });
  assert.equal(short.format(-5, 'minute'), '5 min. ago');
  assert.equal(short.format(-1, 'minute'), '1 min. ago');
  assert.equal(short.format(-3, 'hour'), '3 hr. ago');
  assert.equal(short.format(-3, 'day'), '3 days ago');
  assert.equal(short.format(-1, 'day'), '1 day ago');
  assert.equal(short.format(2, 'week'), 'in 2 wk.');
  const auto = new Rtf('en', { numeric: 'auto' });
  assert.equal(auto.format(-1, 'day'), 'yesterday');
  assert.equal(auto.format(0, 'day'), 'today');
  assert.equal(auto.format(1, 'day'), 'tomorrow');
  assert.equal(auto.format(-1, 'week'), 'last week');
  assert.equal(auto.format(1, 'week'), 'next week');
  const long = new Rtf('en', { style: 'long' });
  assert.equal(long.format(-2, 'minute'), '2 minutes ago');
  assert.throws(() => short.format(1, 'fortnight'), RangeError);
}

console.log('ok');
