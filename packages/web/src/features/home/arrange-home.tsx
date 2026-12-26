import {
  createWerkIcon,
  parseTitleEmoji,
  WerkIcon,
} from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import React from 'react';
import { Button, IconButton } from '@aiostreams/ui/button';
import { Modal } from '@aiostreams/ui/modal';
import { cn } from '@aiostreams/ui/core/styling';
import { libraryLabel } from '@/lib/format';
import { settings, useSetting } from '@/lib/settings';
import {
  arrangeRows,
  canMove,
  DEFAULT_LAYOUT,
  moveRow,
  saveRows,
  setHidden,
  setPinned,
  type ArrangedRow,
} from '@/lib/home/layout';
import { useHomeRows, type HomeRow } from './rows';

const BiChevronDown = createWerkIcon('keyboard_arrow_down');
const BiChevronUp = createWerkIcon('keyboard_arrow_up');
const BiHide = createWerkIcon('visibility_off');
const BiPin = createWerkIcon('bookmark');
const BiShow = createWerkIcon('visibility');
const BiSliderAlt = createWerkIcon('tune');
const BiSolidPin = createWerkIcon('bookmark', true);

type Act = 'up' | 'down' | 'pin' | 'hide';

/**
 * Reorder, pin and hide home's rows. Each change is saved at once, and
 * follows the account to every device.
 */
export function ArrangeHome({
  trigger,
}: {
  /** What opens it, or a plain button. */
  trigger?: React.ReactElement;
}) {
  const [open, setOpen] = React.useState(false);
  return (
    <Modal
      data-ui="dialog"
      data-name="arrange-home"
      open={open}
      onOpenChange={setOpen}
      title={t`Arrange home`}
      description={t`Pinned rows stay at the top. Changes follow your account to every device.`}
      contentClass="max-w-lg"
      trigger={
        trigger ?? (
          <Button
            size="sm"
            intent="gray-subtle"
            className="rounded-full"
            leftIcon={<BiSliderAlt />}
          >
            <Trans>Arrange home</Trans>
          </Button>
        )
      }
    >
      {open && <Editor onDone={() => setOpen(false)} />}
    </Modal>
  );
}

function Editor({ onDone }: { onDone: () => void }) {
  const { rows: offered, keep } = useHomeRows();
  const [layout, setLayout] = useSetting(settings.interface.homeRows);
  const [filter, setFilter] = React.useState('');
  const ids = offered.map((row) => row.id);
  const rows = arrangeRows(ids, layout);
  const byId = new Map(offered.map((row) => [row.id, row]));
  const query = filter.trim().toLowerCase();
  const visibleRows = query
    ? rows.filter((r) => {
        const home = byId.get(r.id);
        const label = parseTitleEmoji(home?.title ?? '').text.toLowerCase();
        const kind = (home?.view ? libraryLabel(home.view) : '')?.toLowerCase() ?? '';
        return label.includes(query) || kind.includes(query);
      })
    : rows;
  const list = React.useRef<HTMLUListElement>(null);
  // The row a button was pressed on moves, so focus is put back on it.
  const refocus = React.useRef<{ id: string; act: Act } | null>(null);

  const change = (next: ArrangedRow[], id: string, act: Act) => {
    refocus.current = { id, act };
    setLayout(saveRows(next, layout, keep));
  };

  React.useLayoutEffect(() => {
    const target = refocus.current;
    if (!target || !list.current) return;
    refocus.current = null;
    const row = list.current.querySelector<HTMLElement>(
      `[data-row="${CSS.escape(target.id)}"]`
    );
    const button = (act: Act) =>
      row?.querySelector<HTMLButtonElement>(`[data-act="${act}"]:enabled`);
    // A row moved to the end of its group can't go further, so the other way is offered.
    const fallback: Record<Act, Act> = {
      up: 'down',
      down: 'up',
      pin: 'hide',
      hide: 'pin',
    };
    (button(target.act) ?? button(fallback[target.act]))?.focus();
  });

  const pinnedCount = visibleRows.filter((r) => r.pinned).length;
  return (
    <div className="space-y-4">
      <div className="relative">
        <WerkIcon
          name="search"
          size={17}
          className="pointer-events-none absolute start-3.5 top-1/2 -translate-y-1/2 text-[var(--mtrl-sys-color-on-surface-variant)]"
        />
        <input
          type="search"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          placeholder={t`Search rows, studios or services…`}
          aria-label={t`Search rows, studios or services`}
          className="h-10 w-full rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] pe-4 ps-10 text-sm text-[var(--mtrl-sys-color-on-surface)] placeholder:text-[var(--mtrl-sys-color-on-surface-variant)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ring)]"
        />
      </div>
      {query && (
        <p className="text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
          <Trans>Clear search to reorder rows.</Trans>
        </p>
      )}
      {visibleRows.length === 0 ? (
        <div className="flex flex-col items-center gap-2 rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] px-4 py-6 text-center">
          <p className="text-sm text-[var(--mtrl-sys-color-on-surface-variant)]">
            <Trans>No rows match “{filter}”.</Trans>
          </p>
          <Button
            size="sm"
            intent="gray-subtle"
            className="rounded-full"
            onClick={() => setFilter('')}
          >
            <Trans>Clear search</Trans>
          </Button>
        </div>
      ) : (
        <ul
          ref={list}
          data-ui="arrange-rows"
          className="werk-m3e-group max-h-[52vh] overflow-y-auto"
        >
        {visibleRows.map((row, index) => (
          <React.Fragment key={row.id}>
            {index === pinnedCount && pinnedCount > 0 && !query && (
              <li aria-hidden className="my-1.5 border-t border-[--border]" />
            )}
            <RowLine
              row={row}
              home={byId.get(row.id)!}
              canUp={!query && canMove(rows, row.id, -1)}
              canDown={!query && canMove(rows, row.id, 1)}
              onMove={(by) =>
                change(
                  moveRow(rows, row.id, by),
                  row.id,
                  by < 0 ? 'up' : 'down'
                )
              }
              onPin={() =>
                change(setPinned(rows, row.id, !row.pinned), row.id, 'pin')
              }
              onHide={() =>
                change(setHidden(rows, row.id, !row.hidden), row.id, 'hide')
              }
            />
          </React.Fragment>
        ))}
        </ul>
      )}
      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-between">
        <Button
          intent="gray-subtle"
          className="rounded-full"
          disabled={!layout.order.length}
          onClick={() => setLayout(DEFAULT_LAYOUT)}
        >
          <Trans>Reset to the default</Trans>
        </Button>
        <Button intent="primary" className="rounded-full" onClick={onDone}>
          <Trans>Done</Trans>
        </Button>
      </div>
    </div>
  );
}

function RowLine({
  row,
  home,
  canUp,
  canDown,
  onMove,
  onPin,
  onHide,
}: {
  row: ArrangedRow;
  home: HomeRow;
  canUp: boolean;
  canDown: boolean;
  onMove: (by: -1 | 1) => void;
  onPin: () => void;
  onHide: () => void;
}) {
  const kind = home.view ? libraryLabel(home.view) : undefined;
  const parsed = parseTitleEmoji(home.title || '');
  const title = parsed.text || t`Untitled library`;
  return (
    <li
      data-row={row.id}
      data-pinned={row.pinned || undefined}
      data-hidden={row.hidden || undefined}
      className="werk-m3e-group-item flex items-center gap-2 px-3 py-2"
    >
      <div className={cn('min-w-0 flex-1', row.hidden && 'opacity-50')}>
        <p className="flex items-center gap-1.5 truncate font-medium">
          {parsed.icon && (
            <WerkIcon
              name={parsed.icon}
              size={16}
              className="shrink-0 text-[var(--mtrl-sys-color-primary)]"
            />
          )}
          <span className="truncate">{title}</span>
        </p>
        <p className="truncate text-sm text-[--muted]">
          {row.hidden
            ? t`Hidden`
            : row.pinned
              ? kind
                ? t`Pinned · ${kind}`
                : t`Pinned`
              : kind}
        </p>
      </div>
      <div className="flex flex-none items-center gap-1">
        <IconButton
          data-act="up"
          size="sm"
          intent="gray-subtle"
          className="rounded-full"
          icon={<BiChevronUp />}
          aria-label={t`Move ${title} up`}
          disabled={!canUp}
          onClick={() => onMove(-1)}
        />
        <IconButton
          data-act="down"
          size="sm"
          intent="gray-subtle"
          className="rounded-full"
          icon={<BiChevronDown />}
          aria-label={t`Move ${title} down`}
          disabled={!canDown}
          onClick={() => onMove(1)}
        />
        <IconButton
          data-act="pin"
          size="sm"
          intent={row.pinned ? 'primary-subtle' : 'gray-subtle'}
          className="rounded-full"
          icon={row.pinned ? <BiSolidPin /> : <BiPin />}
          aria-label={row.pinned ? t`Unpin ${title}` : t`Pin ${title}`}
          aria-pressed={row.pinned}
          onClick={onPin}
        />
        <IconButton
          data-act="hide"
          size="sm"
          intent="gray-subtle"
          className="rounded-full"
          icon={row.hidden ? <BiShow /> : <BiHide />}
          aria-label={row.hidden ? t`Show ${title}` : t`Hide ${title}`}
          aria-pressed={row.hidden}
          onClick={onHide}
        />
      </div>
    </li>
  );
}
