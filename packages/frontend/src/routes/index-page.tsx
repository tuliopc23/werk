import React from 'react';
import { Button } from '@aiostreams/ui/button';
import { WerkIcon } from '@aiostreams/ui/icons';
import { useNavigate } from '@tanstack/react-router';

export function IndexPage() {
  const navigate = useNavigate();

  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'c' || e.key === 'C') {
        navigate({ to: '/stremio/configure' });
      } else if (e.key === 'd' || e.key === 'D') {
        navigate({ to: '/dashboard' });
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [navigate]);

  return (
    <main className="min-h-screen flex flex-col items-center justify-center px-6 py-12 bg-[var(--mtrl-sys-color-surface)] text-[var(--mtrl-sys-color-on-surface)]">
      <section className="w-full max-w-md rounded-[28px] border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-8 sm:p-10 flex flex-col items-center text-center gap-7">
        <div
          role="status"
          aria-live="polite"
          className="inline-flex items-center gap-2 rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container)] px-3 py-1 text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)]"
        >
          <span
            aria-hidden
            className="size-2 rounded-full bg-[var(--mtrl-sys-color-success,#34b872)]"
          />
          <span>Werk · Instance ready</span>
        </div>

        <div className="flex flex-col items-center gap-3.5">
          <img
            src="/logo.png"
            alt="AIOStreams"
            className="max-h-[68px] object-contain"
          />
          <h1 className="text-3xl font-bold tracking-tight text-balance">
            AIOStreams
          </h1>
          <p className="max-w-[36ch] text-sm leading-relaxed text-[var(--mtrl-sys-color-on-surface-variant)] text-balance">
            Configure your streaming addons, filters, and player services, or
            manage this Werk instance from the dashboard.
          </p>
        </div>

        <div className="flex flex-col items-stretch gap-2.5 w-full">
          <Button
            intent="primary"
            className="rounded-full px-6 h-11 font-semibold transition-[border-radius,transform,background-color] duration-200 active:rounded-xl active:scale-[0.98] justify-center gap-2"
            onClick={() => {
              navigate({ to: '/stremio/configure' });
            }}
          >
            <span>Configure</span>
            <kbd className="hidden sm:inline-flex items-center justify-center rounded px-1.5 py-0.5 text-[11px] font-mono bg-black/15 text-current">
              C
            </kbd>
          </Button>
          <Button
            intent="gray-outline"
            className="rounded-full px-6 h-11 font-medium border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-high)] text-[var(--mtrl-sys-color-on-surface)] hover:bg-[var(--mtrl-sys-color-surface-container-highest)] transition-[border-radius,transform,background-color] duration-200 active:rounded-xl active:scale-[0.98] justify-center gap-2"
            onClick={() => navigate({ to: '/dashboard' })}
          >
            <span>Dashboard</span>
            <kbd className="hidden sm:inline-flex items-center justify-center rounded px-1.5 py-0.5 text-[11px] font-mono bg-white/10 text-[var(--mtrl-sys-color-on-surface-variant)]">
              D
            </kbd>
          </Button>
        </div>

        <a
          href="https://aiostreams.org"
          target="_blank"
          rel="noopener noreferrer"
          className="inline-flex items-center gap-1.5 text-sm font-medium text-[var(--mtrl-sys-color-on-surface-variant)] hover:text-[var(--mtrl-sys-color-on-surface)] transition-colors rounded-full px-3 py-1.5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--mtrl-sys-color-on-surface)]"
        >
          <span>Documentation</span>
          <WerkIcon name="open_in_new" size={16} />
        </a>
      </section>
    </main>
  );
}
