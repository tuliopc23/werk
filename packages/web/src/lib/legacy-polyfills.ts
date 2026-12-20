/**
 * Legacy build only, loaded ahead of the app (see rsbuild.config.ts).
 *
 * This is the measured set `output.polyfill: 'usage'` injected for the
 * Chrome 68/69 target, minus the proposal modules it added for names that
 * appear in dependencies without ever being called (Iterator helpers,
 * Set/Map proposal methods, Uint8Array base64, `esnext.*`, and kin), proven
 * by searching the shipped bundles. What a 2020 TV must parse at boot is
 * this list, not core-js's answer to every identifier in node_modules.
 * `AbortSignal.timeout` and `Intl.RelativeTimeFormat` are compat.js's job.
 */

import 'core-js/modules/es.global-this.js';
import 'core-js/modules/es.promise.all-settled.js';
import 'core-js/modules/es.array.at.js';
import 'core-js/modules/es.string.at-alternative.js';
import 'core-js/modules/es.typed-array.at.js';
import 'core-js/modules/es.array.to-sorted.js';
import 'core-js/modules/es.array.flat.js';
import 'core-js/modules/es.array.flat-map.js';
import 'core-js/modules/es.array.unscopables.flat.js';
import 'core-js/modules/es.array.unscopables.flat-map.js';
import 'core-js/modules/es.array.sort.js';
import 'core-js/modules/es.array.reduce.js';
import 'core-js/modules/es.array.reduce-right.js';
import 'core-js/modules/es.array.push.js';
import 'core-js/modules/es.array.unshift.js';
import 'core-js/modules/es.object.from-entries.js';
import 'core-js/modules/es.string.match-all.js';
import 'core-js/modules/es.string.replace-all.js';
import 'core-js/modules/es.map.constructor.js';
import 'core-js/modules/es.map.js';
import 'core-js/modules/es.weak-map.constructor.js';
import 'core-js/modules/es.weak-map.js';
import 'core-js/modules/es.symbol.description.js';
import 'core-js/modules/es.reflect.to-string-tag.js';
import 'core-js/modules/es.regexp.flags.js';
import 'core-js/modules/es.typed-array.set.js';
import 'core-js/modules/es.typed-array.sort.js';
import 'core-js/modules/web.queue-microtask.js';
import 'core-js/modules/web.self.js';
import 'core-js/modules/web.url.to-json.js';
import 'core-js/modules/web.url-search-params.delete.js';
import 'core-js/modules/web.url-search-params.has.js';
import 'core-js/modules/web.url-search-params.size.js';
