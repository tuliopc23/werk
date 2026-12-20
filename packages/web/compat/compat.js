// Fills what Chromium 68/69 lacks, for the legacy TV build. ES2017, no build step.
(function () {
  if (!window.crypto.randomUUID)
    window.crypto.randomUUID = function () {
      return '10000000-1000-4000-8000-100000000000'.replace(
        /[018]/g,
        function (c) {
          return (
            c ^
            (crypto.getRandomValues(new Uint8Array(1))[0] & (15 >> (c / 4)))
          ).toString(16);
        }
      );
    };
  if (window.AbortSignal && !AbortSignal.timeout)
    AbortSignal.timeout = function (ms) {
      var c = new AbortController();
      setTimeout(function () {
        c.abort();
      }, ms);
      return c.signal;
    };
  if (!Element.prototype.replaceChildren)
    Element.prototype.replaceChildren = function () {
      while (this.firstChild) this.removeChild(this.firstChild);
      this.append.apply(this, arguments);
    };

  if (!Element.prototype.toggleAttribute)
    Element.prototype.toggleAttribute = function (name, force) {
      var on = force === undefined ? !this.hasAttribute(name) : !!force;
      if (on) this.setAttribute(name, this.getAttribute(name) || '');
      else this.removeAttribute(name);
      return on;
    };

  // No `:focus-visible` before Chrome 86, and its selector throws there. A TV's
  // focus only comes from the remote, so `:focus` means the same here.
  var focusVisible = true;
  try {
    document.querySelector(':focus-visible');
  } catch (e) {
    focusVisible = false;
  }
  if (!focusVisible)
    ['matches', 'webkitMatchesSelector', 'closest'].forEach(function (name) {
      var native = Element.prototype[name];
      if (!native) return;
      Element.prototype[name] = function (selector) {
        return native.call(
          this,
          typeof selector === 'string'
            ? selector.split(':focus-visible').join(':focus')
            : selector
        );
      };
    });

  // Animations: `finished` and `getAnimations` are Chrome 84.
  if (Element.prototype.animate && !Element.prototype.getAnimations) {
    var animate = Element.prototype.animate;
    if (!window.KeyframeEffect) window.KeyframeEffect = function () {};
    Element.prototype.getAnimations = function () {
      return (this.__werkAnimations || []).slice();
    };
    Element.prototype.animate = function () {
      var el = this;
      var animation = animate.apply(el, arguments);
      var cancel = animation.cancel;
      var done = false;
      animation.finished = new Promise(function (resolve, reject) {
        function remove() {
          var list = el.__werkAnimations;
          if (!list) return;
          var idx = list.indexOf(animation);
          if (idx >= 0) list.splice(idx, 1);
        }
        animation.onfinish = function () {
          done = true;
          remove();
          resolve(animation);
        };
        animation.cancel = function () {
          cancel.call(animation);
          remove();
          if (!done) reject(new DOMException('Cancelled', 'AbortError'));
        };
      });
      animation.finished.catch(function () {});
      (el.__werkAnimations = el.__werkAnimations || []).push(animation);
      return animation;
    };
  }

  ['arrayBuffer', 'text'].forEach(function (name) {
    if (!Blob.prototype[name])
      Blob.prototype[name] = function () {
        var blob = this;
        return new Promise(function (resolve, reject) {
          var reader = new FileReader();
          reader.onload = function () {
            resolve(reader.result);
          };
          reader.onerror = function () {
            reject(reader.error);
          };
          reader[name === 'text' ? 'readAsText' : 'readAsArrayBuffer'](blob);
        });
      };
  });

  // Each language's own name, for where `Intl.DisplayNames` is missing.
  var AUTONYMS = {
    ar: 'العربية',
    ca: 'català',
    de: 'Deutsch',
    el: 'Ελληνικά',
    en: 'English',
    'en-GB': 'British English',
    es: 'español',
    fi: 'suomi',
    fr: 'français',
    he: 'עברית',
    id: 'Indonesia',
    it: 'italiano',
    ms: 'Melayu',
    nb: 'norsk bokmål',
    nl: 'Nederlands',
    pl: 'polski',
    pt: 'português',
    'pt-BR': 'português (Brasil)',
    ro: 'română',
    ru: 'русский',
    sl: 'slovenščina',
    sv: 'svenska',
    tr: 'Türkçe',
    vi: 'Tiếng Việt',
    'zh-Hans': '简体中文',
  };
  if (window.Intl && !Intl.DisplayNames)
    Intl.DisplayNames = function (locales) {
      var shown = String([].concat(locales || 'en')[0]);
      this.of = function (code) {
        return code.split('-')[0] === shown.split('-')[0]
          ? AUTONYMS[code] || AUTONYMS[code.split('-')[0]]
          : undefined;
      };
    };
  if (window.Intl && !Intl.ListFormat)
    Intl.ListFormat = function () {
      this.format = function (list) {
        return Array.from(list).join(', ');
      };
    };
  if (window.Intl && !Intl.Segmenter)
    Intl.Segmenter = function () {
      this.segment = function (text) {
        var parts = [];
        Array.from(text).forEach(function (c) {
          var last = parts.length - 1;
          var joins =
            last >= 0 &&
            (/[\u200d\ufe0f\u20e3]|\ud83c[\udffb-\udfff]|[\u0300-\u036f]/.test(
              c
            ) ||
              /\u200d$/.test(parts[last].segment) ||
              (/^\ud83c[\udde6-\uddff]$/.test(c) &&
                /^\ud83c[\udde6-\uddff]$/.test(parts[last].segment)));
          if (joins) parts[last].segment += c;
          else parts.push({ segment: c });
        });
        return parts;
      };
    };

  // The guide's sticky titles use `max()` of a live scroll, Chrome 79.
  if (!(window.CSS && CSS.supports('width', 'max(1px, 2px)')))
    document.addEventListener(
      'scroll',
      function (e) {
        var root = e.target;
        if (!root.style || !root.style.getPropertyValue('--guide-scroll'))
          return;
        var scroll =
          parseFloat(root.style.getPropertyValue('--guide-scroll')) || 0;
        var cells = root.querySelectorAll('[data-ui=guide-cell]');
        for (var i = 0; i < cells.length; i++) {
          var text = cells[i].querySelector('[data-name=text]');
          if (!text) continue;
          var x = parseFloat(cells[i].style.getPropertyValue('--x')) || 0;
          var w = parseFloat(cells[i].style.getPropertyValue('--w')) || 0;
          text.style.paddingLeft =
            Math.max(8, Math.min(scroll - x + 8, w - 48)) + 'px';
        }
      },
      true
    );

  function flexGapWorks() {
    var box = document.createElement('div');
    box.style.cssText =
      'display:flex;flex-direction:column;row-gap:1px;position:absolute';
    box.appendChild(document.createElement('div'));
    box.appendChild(document.createElement('div'));
    document.documentElement.appendChild(box);
    var works = box.scrollHeight === 1;
    box.remove();
    return works;
  }

  function start() {
    var needGap = !flexGapWorks();
    var needRatio = !(window.CSS && CSS.supports('aspect-ratio', '1'));
    // The legacy CSS holds no `:has()`, so it needs the marks on any engine.
    var needHas = true;

    var SIDES = ['marginLeft', 'marginRight', 'marginTop', 'marginBottom'];
    var hasRules = null;

    function unset(el) {
      if (!el.__werkGap) return;
      SIDES.forEach(function (s) {
        if (el.__werkGap[s] !== undefined) el.style[s] = el.__werkGap[s];
      });
      el.__werkGap = null;
    }
    function add(el, side, px) {
      el.__werkGap = el.__werkGap || {};
      if (el.__werkGap[side] === undefined) el.__werkGap[side] = el.style[side];
      el.style[side] = px + 'px';
    }

    // Each pass writes, then reads, then writes, for the engine to work the
    // styles out once instead of after every change.
    function clearGap(el) {
      var kids = el.children;
      for (var i = 0; i < kids.length; i++) unset(kids[i]);
      if (el.__werkWrap) {
        el.style.marginBottom = el.style.marginRight = '';
        el.__werkWrap = false;
      }
    }

    function gap(el, style, writes) {
      if (style.display !== 'flex' && style.display !== 'inline-flex') return;
      var x = parseFloat(style.columnGap) || 0;
      var y = parseFloat(style.rowGap) || 0;
      if (!x && !y) return;
      var column = style.flexDirection.indexOf('column') === 0;
      var reverse = style.flexDirection.indexOf('reverse') > 0;
      var wrap = style.flexWrap !== 'nowrap';
      var kids = el.children;
      var flow = [];
      for (var i = 0; i < kids.length; i++) {
        var s = getComputedStyle(kids[i]);
        if (
          s.display !== 'none' &&
          s.position !== 'absolute' &&
          s.position !== 'fixed'
        )
          flow.push(kids[i]);
      }
      function plan(kid, side, px) {
        var base = parseFloat(getComputedStyle(kid)[side]) || 0;
        writes.push(function () {
          add(kid, side, base + px);
        });
      }
      if (wrap && !column) {
        flow.forEach(function (k) {
          if (x) plan(k, 'marginRight', x);
          if (y) plan(k, 'marginBottom', y);
        });
        writes.push(function () {
          if (x) el.style.marginRight = -x + 'px';
          if (y) el.style.marginBottom = -y + 'px';
          el.__werkWrap = true;
        });
        return;
      }
      var side = column
        ? reverse
          ? 'marginBottom'
          : 'marginTop'
        : reverse !== (style.direction === 'rtl')
          ? 'marginRight'
          : 'marginLeft';
      var size = column ? y : x;
      if (size) for (i = 1; i < flow.length; i++) plan(flow[i], side, size);
    }

    function ratio(el, style, writes) {
      var r = parseFloat(style.getPropertyValue('--werk-ar'));
      if (!r) {
        if (el.__werkRatio)
          writes.push(function () {
            el.style.height = '';
            el.__werkRatio = false;
          });
        return;
      }
      var w = el.offsetWidth;
      if (!w) return;
      var h = Math.round(w / r) + 'px';
      if (el.style.height !== h)
        writes.push(function () {
          el.style.height = h;
          el.__werkRatio = true;
        });
    }

    function has() {
      if (hasRules === null) {
        var raw = getComputedStyle(document.documentElement)
          .getPropertyValue('--werk-has')
          .trim();
        if (!raw) return;
        hasRules = decodeURIComponent(raw.slice(1, -1))
          .split(';;')
          .map(function (row) {
            var p = row.split('|');
            return { id: p[0], base: p[1], inner: p[2] };
          });
      }
      var next = new Map();
      hasRules.forEach(function (rule) {
        var els;
        try {
          els = document.querySelectorAll(rule.base);
        } catch (e) {
          return;
        }
        for (var i = 0; i < els.length; i++) {
          var found = false;
          try {
            found = rule.inner.split(',').some(function (inner) {
              inner = inner.trim();
              return !!els[i].querySelector(
                ':scope ' + (inner.charAt(0) === '>' ? inner : ' ' + inner)
              );
            });
          } catch (e) {}
          if (found) next.set(els[i], (next.get(els[i]) || []).concat(rule.id));
        }
      });
      var marked = document.querySelectorAll('[data-werk-has]');
      for (var j = 0; j < marked.length; j++)
        if (!next.has(marked[j])) marked[j].removeAttribute('data-werk-has');
      next.forEach(function (ids, el) {
        var value = ids.join(' ');
        if (el.getAttribute('data-werk-has') !== value)
          el.setAttribute('data-werk-has', value);
      });
    }

    var dirty = new Set();
    var queued = false;
    function flush() {
      queued = false;
      if (needHas) has();
      var list = Array.from(dirty).filter(function (el) {
        return el.nodeType === 1 && el.isConnected;
      });
      dirty.clear();
      if (needGap) list.forEach(clearGap);
      // Heights after margins, which can change how wide a box ends up.
      if (needGap) pass(list, gap);
      if (needRatio) pass(list, ratio);
    }
    function pass(list, plan) {
      var writes = [];
      list.forEach(function (el) {
        plan(el, getComputedStyle(el), writes);
      });
      writes.forEach(function (write) {
        write();
      });
    }
    function queue(el, deep) {
      if (!el || el.nodeType !== 1) return;
      dirty.add(el);
      if (el.parentElement) dirty.add(el.parentElement);
      if (deep) {
        var all = el.getElementsByTagName('*');
        for (var i = 0; i < all.length; i++) dirty.add(all[i]);
      }
      if (!queued) {
        queued = true;
        requestAnimationFrame(flush);
      }
    }

    new MutationObserver(function (records) {
      records.forEach(function (r) {
        if (r.type === 'childList') {
          queue(r.target, false);
          r.addedNodes.forEach(function (n) {
            queue(n, true);
          });
        } else
          queue(
            r.target,
            r.attributeName !== 'class' || r.target === document.documentElement
          );
      });
    }).observe(document.documentElement, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['class', 'hidden', 'data-state', 'dir'],
    });
    function all() {
      queue(document.body, true);
    }
    window.addEventListener('resize', all);
    window.addEventListener('load', all);
    // Styles and artwork settle after the first paint.
    [0, 500, 1500, 4000].forEach(function (ms) {
      setTimeout(all, ms);
    });
  }

  if (document.body) start();
  else document.addEventListener('DOMContentLoaded', start);
})();
