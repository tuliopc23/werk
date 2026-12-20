import { currentHost } from './hosts';
import { isTextField } from './input/focus';
import { startFramePace } from './perf/tier';
import { recordErrors } from './perf/errors';
import { ensureAudioService } from './hosts/tizen/audio-convert';

/**
 * A TV lays the page out at 1280 x 720 whatever its resolution, a size read
 * from across a room, which also gives it the wide layout.
 */
export function setupTv(): void {
  if (!currentHost().tv) return;
  document.documentElement.dataset.tv = '';
  startFramePace();
  recordErrors();
  // Versions rank by what the TV plays, which depends on its audio service.
  // Legacy TVs start it only when a conversion actually needs it (the player
  // and Diagnostics do), so boot does not pay for a service most files skip.
  if (currentHost().name === 'tizen' && !__LEGACY_TV__)
    void ensureAudioService();
  // The legacy debug overlay: last keys on screen, set `werk.debug` to see it.
  if (__LEGACY_TV__) {
    let debug = false;
    try {
      debug = localStorage.getItem('werk.debug') === '1';
    } catch {}
    if (debug && !document.getElementById('werk-debug-overlay')) {
      const overlay = document.createElement('div');
      overlay.id = 'werk-debug-overlay';
      overlay.style.cssText =
        'position:fixed;left:8px;bottom:8px;z-index:9999;max-width:70vw;background:rgba(0,0,0,.85);color:#fff;font:11px monospace;padding:6px 8px;white-space:pre-line;pointer-events:none';
      document.body.appendChild(overlay);
    }
  }
  document
    .querySelector('meta[name="viewport"]')
    ?.setAttribute('content', 'width=1280, viewport-fit=cover');
  // webOS opens its keyboard on Select, and a read-only field never gets that.
  if (currentHost().name !== 'webos') keyboardOnSelect();
}

type Field = HTMLInputElement | HTMLTextAreaElement;

const asField = (target: EventTarget | null): Field | null =>
  (target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement) &&
  isTextField(target)
    ? target
    : null;

const highlighted = (field: Field) =>
  !!document
    .getElementById(field.getAttribute('aria-controls') ?? '')
    ?.querySelector('[aria-selected="true"]');

/**
 * Android TV opens the keyboard as soon as a field takes focus, and the
 * keyboard then takes the remote. A field stays read-only until Select, which
 * the WebView only hands the page for a field it can't type in.
 */
function keyboardOnSelect(): void {
  const waiting = new WeakSet<Field>();
  let opening: Field | null = null;
  const hold = (field: Field) => {
    field.readOnly = true;
    waiting.add(field);
  };
  const release = (field: Field) => {
    if (!waiting.delete(field)) return;
    field.readOnly = false;
  };
  document.addEventListener('focusin', (e) => {
    const field = asField(e.target);
    if (!field || field === opening || field.readOnly) return;
    hold(field);
  });
  document.addEventListener(
    'keydown',
    (e) => {
      const field = asField(e.target);
      if (!field) return;
      // Moving through an open list's options leaves Select to pick one.
      if (
        (e.key === 'ArrowDown' || e.key === 'ArrowUp') &&
        field.getAttribute('aria-expanded') === 'true' &&
        !field.readOnly
      )
        hold(field);
      if (e.key !== 'Enter') return;
      // In an open list's filter, Enter picks the highlighted option; with none, it types.
      if (field.getAttribute('aria-expanded') === 'true' && highlighted(field))
        return;
      if (!waiting.has(field)) {
        // The keyboard's own Enter puts it away, leaving the field read-only.
        if (field instanceof HTMLInputElement) {
          field.blur();
          field.focus();
        }
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      release(field);
      // Focus again on an editable field opens the keyboard.
      opening = field;
      field.blur();
      field.focus();
      opening = null;
    },
    true
  );
  document.addEventListener('focusout', (e) => {
    const field = asField(e.target);
    if (field) release(field);
  });
}
