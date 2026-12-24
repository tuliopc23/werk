import { createWerkIcon } from '@aiostreams/ui/icons';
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
  const ids = offered.map((row) => row.id);
  const rows = arrangeRows(ids, layout);
  const byId = new Map(offered.map((row) => [row.id, row]));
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

  const pinnedCount = rows.filter((r) => r.pinned).length;
  return (
    <div className="space-y-4">
      <ul ref={list} data-ui="arrange-rows" className="space-y-1.5">
        {rows.map((row, index) => (
          <React.Fragment key={row.id}>
            {index === pinnedCount && pinnedCount > 0 && (
              <li aria-hidden className="border-t border-[--border] pt-1.5" />
            )}
            <RowLine
              row={row}
              home={byId.get(row.id)!}
              canUp={canMove(rows, row.id, -1)}
              canDown={canMove(rows, row.id, 1)}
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
  const title = home.title || t`Untitled library`;
  return (
    <li
      data-row={row.id}
      data-pinned={row.pinned || undefined}
      data-hidden={row.hidden || undefined}
      className="flex items-center gap-2 rounded-xl bg-[--subtle] px-3 py-2"
    >
      <div className={cn('min-w-0 flex-1', row.hidden && 'opacity-50')}>
        <p className="truncate font-medium">{title}</p>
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
