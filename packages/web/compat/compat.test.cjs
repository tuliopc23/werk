// Runs the real compat.js against a stub DOM, as the legacy TV build ships it.
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, 'compat.js'), 'utf8');

/** Loads compat.js into a sandbox; `focusVisible` says whether the engine knows the selector. */
function load({ focusVisible }) {
  const seen = [];
  const Element = function () {};
  Element.prototype.matches = function (selector) {
    seen.push(['matches', selector]);
    return true;
  };
  Element.prototype.closest = function (selector) {
    seen.push(['closest', selector]);
    return null;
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
  return { el: new Element(), seen, original, current: Element.prototype.matches };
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

// A modern engine keeps its own `matches`, untouched.
{
  const { original, current, el, seen } = load({ focusVisible: true });

  assert.equal(current, original, 'matches is left in place');
  el.matches(':focus-visible');
  assert.deepEqual(seen, [['matches', ':focus-visible']]);
}

console.log('ok');
