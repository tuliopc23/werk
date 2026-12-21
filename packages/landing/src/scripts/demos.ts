export function initDemos() {
  // Spoiler Mode interactive toggle
  document
    .querySelectorAll<HTMLElement>('[data-spoiler-demo]')
    .forEach((wrap) => {
      const btn = wrap.querySelector<HTMLButtonElement>(
        '[data-spoiler-toggle]'
      );
      const score = wrap.querySelector<HTMLElement>('[data-spoiler-score]');
      const status = wrap.querySelector<HTMLElement>('[data-spoiler-status]');
      const labelEl = wrap.querySelector<HTMLElement>('[data-spoiler-label]');
      if (!btn || !score) return;

      btn.addEventListener('click', () => {
        const masked = btn.getAttribute('aria-pressed') === 'true';
        const next = !masked;
        btn.setAttribute('aria-pressed', String(next));
        score.dataset.masked = String(next);
        score.textContent = next
          ? (score.dataset.hidden ?? '– : –')
          : (score.dataset.real ?? '2 – 1');
        if (status) {
          status.textContent = next
            ? (status.dataset.hidden ?? 'LIVE')
            : (status.dataset.real ?? "LIVE · 68'");
        }
        if (labelEl) {
          labelEl.textContent = next
            ? (btn.dataset.off ?? 'Reveal score')
            : (btn.dataset.on ?? 'Enable spoiler-free');
        }
      });
    });

  // Telemetry HUD interactive toggle
  document
    .querySelectorAll<HTMLElement>('[data-telemetry-demo]')
    .forEach((wrap) => {
      const btn = wrap.querySelector<HTMLButtonElement>(
        '[data-telemetry-toggle]'
      );
      const panel = wrap.querySelector<HTMLElement>('[data-telemetry-panel]');
      if (!btn || !panel) return;

      btn.addEventListener('click', () => {
        const open = panel.dataset.open !== 'false';
        const next = !open;
        panel.dataset.open = String(next);
        btn.setAttribute('aria-pressed', String(next));
        btn.textContent = next
          ? (btn.dataset.hide ?? 'Hide panel')
          : (btn.dataset.show ?? 'Show panel');
      });
    });

  // 3-Stage Failover interactive scrubber
  document
    .querySelectorAll<HTMLElement>('[data-failover-demo]')
    .forEach((wrap) => {
      const tabs = Array.from(
        wrap.querySelectorAll<HTMLButtonElement>('[data-failover-tab]')
      );
      const title = wrap.querySelector<HTMLElement>('[data-failover-title]');
      const body = wrap.querySelector<HTMLElement>('[data-failover-body]');
      const bar = wrap.querySelector<HTMLElement>('[data-failover-fill]');
      if (!tabs.length) return;

      tabs.forEach((tab) => {
        tab.addEventListener('click', () => {
          tabs.forEach((t) =>
            t.setAttribute('aria-pressed', String(t === tab))
          );
          if (title) title.textContent = tab.dataset.title ?? '';
          if (body) body.textContent = tab.dataset.body ?? '';
          if (bar) {
            bar.style.width = tab.dataset.progress ?? '50%';
            bar.style.backgroundColor = tab.dataset.color ?? 'var(--signal)';
          }
        });
      });
    });
}
