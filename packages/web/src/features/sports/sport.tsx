import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import type { IconType } from 'react-icons';
import type { SportKey } from '@aiostreams/core/src/sports/types';

const IconSoccer = createWerkIcon('sports_soccer');
const IconRugby = createWerkIcon('sports_rugby');
const IconBasketball = createWerkIcon('sports_basketball');
const IconMotorsport = createWerkIcon('sports_motorsports');
const IconFootball = createWerkIcon('sports_football');
const IconHockey = createWerkIcon('sports_hockey');
const IconBaseball = createWerkIcon('sports_baseball');
const IconTennis = createWerkIcon('sports_tennis');
const IconMma = createWerkIcon('sports_mma');

/** The sports in the order Browse by sport lists them. */
export const SPORT_ORDER: readonly SportKey[] = [
  'soccer',
  'rugby',
  'basketball',
  'racing',
  'football',
  'hockey',
  'baseball',
  'tennis',
  'mma',
];

const ICONS: Record<SportKey, IconType> = {
  soccer: IconSoccer,
  rugby: IconRugby,
  basketball: IconBasketball,
  football: IconFootball,
  hockey: IconHockey,
  baseball: IconBaseball,
  racing: IconMotorsport,
  tennis: IconTennis,
  mma: IconMma,
};

export function sportName(sport: SportKey): string {
  switch (sport) {
    case 'soccer':
      return t`Football`;
    case 'rugby':
      return t`Rugby`;
    case 'basketball':
      return t`Basketball`;
    case 'football':
      return t`American football`;
    case 'hockey':
      return t`Ice hockey`;
    case 'baseball':
      return t`Baseball`;
    case 'racing':
      return t`Motorsport`;
    case 'tennis':
      return t`Tennis`;
    case 'mma':
      return t`MMA`;
  }
}

export function SportIcon({
  sport,
  className,
}: {
  sport: SportKey;
  className?: string;
}) {
  const Icon = ICONS[sport];
  return <Icon aria-hidden className={className} />;
}
