import { createLive, type Live } from '@/lib/live-value';

export interface CaughtError {
  at: number;
  message: string;
}

const LIMIT = 20;
const MESSAGE_MAX = 300;

const caught = createLive<readonly CaughtError[]>([]);

/** The last errors this page caught, newest first, for the diagnostics page. */
export const caughtErrors: Live<readonly CaughtError[]> = caught;

/**
 * Query strings can carry a session token (a stream's `api_key`), so they are
 * cut before a message is kept. The text stays on this device.
 */
export function redact(text: string): string {
  return text
    .replace(/(https?:\/\/[^\s'"<>)]+?)\?[^\s'"<>)]*/g, '$1?…')
    .slice(0, MESSAGE_MAX);
}

export function noteError(message: string, at: number = Date.now()): void {
  caught.set(
    [{ at, message: redact(message) }, ...caught.get()].slice(0, LIMIT)
  );
}

function describe(reason: unknown): string {
  if (reason instanceof Error) return reason.message || reason.name;
  return String(reason);
}

let installed = false;

/** Keeps the errors a TV's page throws, which nothing else shows. */
export function recordErrors(): void {
  if (installed) return;
  installed = true;
  window.addEventListener('error', (e) =>
    noteError(e.message || describe(e.error))
  );
  window.addEventListener('unhandledrejection', (e) =>
    noteError(describe(e.reason))
  );
}
