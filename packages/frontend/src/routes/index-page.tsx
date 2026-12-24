import React from 'react';
import { Button } from '@aiostreams/ui/button';
import { WerkIcon } from '@aiostreams/ui/icons';
import { useNavigate } from '@tanstack/react-router';

type HealthState = 'checking' | 'ready' | 'offline';

export function IndexPage() {
  const navigate = useNavigate();
  const [health, setHealth] = React.useState<HealthState>('checking');

  const checkStatus = React.useCallback((signal?: AbortSignal) => {
    setHealth('checking');
    fetch('/api/v1/status', { signal })
      .then((res) => setHealth(res.ok ? 'ready' : 'offline'))
      .catch(() => {
        if (!signal?.aborted) setHealth('offline');
      });
  }, []);

  React.useEffect(() => {
    const controller = new AbortController();
    checkStatus(controller.signal);
    return () => controller.abort();
  }, [checkStatus]);

  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName;
      if (
        tag === 'INPUT' ||
        tag === 'TEXTAREA' ||
        tag === 'SELECT' ||
        target?.isContentEditable
      ) {
        return;
      }
      if (e.key === 'c' || e.key === 'C') {
        navigate({ to: '/stremio/configure' });
      } else if (e.key === 'd' || e.key === 'D') {
        navigate({ to: '/dashboard' });
      } else if ((e.key === 'r' || e.key === 'R') && health === 'offline') {
        checkStatus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [navigate, health, checkStatus]);

  const statusLabel =
    health === 'ready'
      ? 'Instance ready'
      : health === 'offline'
        ? 'Instance unreachable'
        : 'Checking instance…';
  const statusDotClass =
    health === 'ready'
      ? 'bg-[var(--mtrl-sys-color-success,#34b872)]'
      : health === 'offline'
        ? 'bg-[var(--mtrl-sys-color-error,#e05555)]'
        : 'bg-[var(--mtrl-sys-color-tertiary,#d99b26)]';

  return (
    <main className="min-h-screen flex flex-col items-center justify-center px-6 py-12 bg-[var(--mtrl-sys-color-surface)] text-[var(--mtrl-sys-color-on-surface)]">
      <section className="w-full max-w-md rounded-[28px] border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-8 sm:p-10 flex flex-col items-center text-center gap-6">
        <div className="flex flex-col items-center gap-2">
          <div
            role="status"
            aria-live="polite"
            className="inline-flex items-center gap-2 rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container)] px-3 py-1 text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)]"
          >
            <span
              aria-hidden
              className={`size-2 rounded-full ${statusDotClass}`}
            />
            <span>{statusLabel}</span>
            {health === 'offline' && (
              <button
                type="button"
                aria-keyshortcuts="r"
                onClick={() => checkStatus()}
                className="relative ml-1 inline-flex items-center gap-1 rounded-full bg-[var(--mtrl-sys-color-surface-container-high)] px-2.5 py-0.5 text-xs font-semibold text-[var(--mtrl-sys-color-on-surface)] hover:bg-[var(--mtrl-sys-color-surface-container-highest)] before:absolute before:-inset-x-2 before:-inset-y-2.5 before:content-[''] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--mtrl-sys-color-on-surface)]"
              >
                <span>Retry</span>
                <kbd className="hidden sm:inline font-sans font-semibold text-[10px] opacity-80">
                  R
                </kbd>
              </button>
            )}
          </div>
          {health === 'offline' && (
            <p className="max-w-[36ch] text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
              The server did not answer. Check that it is running and retry
              before saving changes.
            </p>
          )}
        </div>

        <div className="flex flex-col items-center gap-3">
          <div className="inline-flex items-start gap-2.5">
            <div className="flex flex-col">
              <h1 className="text-4xl font-extrabold tracking-[0.02em] leading-none">
                WERK
              </h1>
              <span
                aria-hidden="true"
                className="mt-1.5 block h-[3px] w-full rounded-full bg-[var(--mtrl-sys-color-primary,#e64415)]"
              />
            </div>
            <svg
              aria-hidden="true"
              width="20"
              height="20"
              viewBox="0 0 24 24"
              className="mt-0.5 shrink-0"
            >
              {[0, 1, 2].map((row) =>
                [0, 1, 2].map((col) => {
                  const isSignal = row === 0 && col === 2;
                  return (
                    <circle
                      key={`${row}-${col}`}
                      cx={5 + col * 7}
                      cy={5 + row * 7}
                      r={2.1}
                      fill={
                        isSignal
                          ? 'var(--mtrl-sys-color-primary, #e64415)'
                          : 'var(--mtrl-sys-color-on-surface-variant, #96938a)'
                      }
                      opacity={isSignal ? 1 : 0.45}
                    />
                  );
                })
              )}
            </svg>
          </div>
          <p className="max-w-[36ch] text-sm leading-relaxed text-[var(--mtrl-sys-color-on-surface-variant)] text-balance mt-1">
            Set up your streaming addons and filters, or manage this server from
            the dashboard.
          </p>
        </div>

        <div className="flex flex-col items-stretch gap-3 w-full">
          <Button
            intent="primary"
            aria-keyshortcuts="c"
            className="!h-auto w-full rounded-2xl px-5 py-3 font-semibold transition-[border-radius,transform,background-color] duration-200 active:rounded-xl active:scale-[0.98]"
            onClick={() => {
              navigate({ to: '/stremio/configure' });
            }}
          >
            <span className="flex w-full items-center justify-between gap-3">
              <span className="flex flex-col items-start text-left leading-snug">
                <span className="text-sm font-semibold">Configure addons</span>
                <span className="text-xs font-medium text-[#141413]">
                  Sources, filters &amp; player setup
                </span>
              </span>
              <kbd className="hidden sm:inline-flex shrink-0 items-center justify-center rounded-md border border-black/30 bg-transparent px-2 py-0.5 text-xs font-sans font-semibold text-[#141413]">
                C
              </kbd>
            </span>
          </Button>
          <Button
            intent="gray-outline"
            aria-keyshortcuts="d"
            className="!h-auto w-full rounded-2xl px-5 py-3 font-medium border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-high)] !text-[var(--mtrl-sys-color-on-surface)] hover:bg-[var(--mtrl-sys-color-surface-container-highest)] transition-[border-radius,transform,background-color] duration-200 active:rounded-xl active:scale-[0.98]"
            onClick={() => navigate({ to: '/dashboard' })}
          >
            <span className="flex w-full items-center justify-between gap-3">
              <span className="flex flex-col items-start text-left leading-snug">
                <span className="text-sm font-semibold">
                  Instance dashboard
                </span>
                <span className="text-xs font-normal text-[var(--mtrl-sys-color-on-surface-variant)]">
                  Users, engine &amp; server controls
                </span>
              </span>
              <kbd className="hidden sm:inline-flex shrink-0 items-center justify-center rounded-md border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container)] px-2 py-0.5 text-xs font-sans font-semibold text-[var(--mtrl-sys-color-on-surface)]">
                D
              </kbd>
            </span>
          </Button>
        </div>

        <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-2 pt-1">
          <a
            href="/jellyfin-web"
            className="inline-flex min-h-11 whitespace-nowrap items-center gap-1.5 text-sm font-medium text-[var(--mtrl-sys-color-on-surface-variant)] hover:text-[var(--mtrl-sys-color-on-surface)] transition-colors rounded-full px-3 py-2 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--mtrl-sys-color-on-surface)]"
          >
            <WerkIcon name="play_arrow" size={16} filled />
            <span>Open player</span>
          </a>
          <a
            href="https://aiostreams.org"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex min-h-11 whitespace-nowrap items-center gap-1.5 text-sm font-medium text-[var(--mtrl-sys-color-on-surface-variant)] hover:text-[var(--mtrl-sys-color-on-surface)] transition-colors rounded-full px-3 py-2 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--mtrl-sys-color-on-surface)]"
          >
            <span>Documentation</span>
            <WerkIcon name="open_in_new" size={16} />
          </a>
        </div>
      </section>
    </main>
  );
}
