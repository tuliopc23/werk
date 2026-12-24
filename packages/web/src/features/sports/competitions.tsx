import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { Trans } from '@lingui/react/macro';
import { COMPETITIONS } from '@aiostreams/core/src/sports/catalog';
import type { Competition } from '@aiostreams/core/src/sports/types';
import { Anchor } from '@/components/anchor';
import { to } from '@/lib/paths';
import { Crest, leagueLogo, useWerkThemeChange } from './parts';
import { useLeaguePins } from './pins';
import { LeaguePicker } from './league-picker';
import { SPORT_ORDER, SportIcon, sportName } from './sport';

const PiSlidersHorizontalBold = createWerkIcon('tune');

/** Your leagues first, then every competition Werk knows, by sport. */
export function Competitions() {
  const pins = useLeaguePins();
  const [picking, setPicking] = React.useState(false);
  const mine = pins.list
    .map((key) => COMPETITIONS.find((c) => c.key === key))
    .filter((c): c is Competition => !!c);
  const sports = SPORT_ORDER.map((sport) => ({
    sport,
    list: COMPETITIONS.filter((c) => c.sport === sport),
  })).filter((group) => group.list.length);
  return (
    <div data-nav-start className="space-y-8">
      <section data-ui="sports-section">
        <h2 data-ui="sports-section-head">
          <span>
            <Trans>Your leagues</Trans>
          </span>
          <button
            type="button"
            data-ui="sports-pill"
            onClick={() => setPicking(true)}
          >
            <PiSlidersHorizontalBold aria-hidden />
            <Trans>Choose leagues</Trans>
          </button>
        </h2>
        {mine.length ? (
          <Tiles list={mine} />
        ) : (
          <p className="text-[--muted]">
            <Trans>
              No leagues chosen. Their matches fill the Today page once you pick
              some.
            </Trans>
          </p>
        )}
      </section>
      {sports.map(({ sport, list }) => (
        <section key={sport} data-ui="sports-section">
          <h2 data-ui="sports-section-head">
            <span className="flex items-center gap-2">
              <SportIcon sport={sport} />
              {sportName(sport)}
            </span>
          </h2>
          <Tiles list={list} />
        </section>
      ))}
      <LeaguePicker open={picking} onClose={() => setPicking(false)} />
    </div>
  );
}

function Tiles({ list }: { list: readonly Competition[] }) {
  useWerkThemeChange();
  return (
    <div data-ui="competition-grid" data-nav-wrap data-nav-group>
      {list.map((c) => (
        <Anchor
          key={c.key}
          data-ui="competition-tile"
          href={`#${to.competition(c.key)}`}
        >
          {c.logo ? (
            <Crest name={c.name} src={leagueLogo(c)} />
          ) : (
            <span data-ui="crest" data-size="md" data-round>
              <SportIcon sport={c.sport} />
            </span>
          )}
          <span className="truncate">{c.name}</span>
        </Anchor>
      ))}
    </div>
  );
}
