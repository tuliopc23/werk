import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { Modal } from '@aiostreams/ui/modal';
import { COMPETITIONS } from '@aiostreams/core/src/sports/catalog';
import { useLeaguePins } from './pins';
import { Crest, leagueLogo, useWerkThemeChange } from './parts';

const PiCheckBold = createWerkIcon('check');

export function LeaguePicker({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  useWerkThemeChange();
  const pins = useLeaguePins();
  return (
    <Modal
      data-ui="dialog"
      data-name="leagues"
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={t`Leagues`}
      contentClass="max-w-2xl"
    >
      <div data-ui="league-grid" data-nav-wrap data-nav-group>
        {COMPETITIONS.map((c) => (
          <button
            key={c.key}
            type="button"
            aria-pressed={pins.has(c.key)}
            onClick={() => pins.toggle(c.key)}
          >
            <Crest name={c.name} src={leagueLogo(c)} size="sm" />
            <span className="truncate">{c.name}</span>
            {pins.has(c.key) && <PiCheckBold className="ms-auto flex-none" />}
          </button>
        ))}
      </div>
    </Modal>
  );
}
