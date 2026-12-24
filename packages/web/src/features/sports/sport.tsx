import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import type { IconType } from 'react-icons';
import type { SportKey } from '@aiostreams/core/src/sports/types';

const PiBaseballBold = createWerkIcon('info');
const PiBasketballBold = createWerkIcon('info');
const PiBoxingGloveBold = createWerkIcon('extension');
const PiFlagCheckeredBold = createWerkIcon('language');
const PiFootballBold = createWerkIcon('sports_soccer');
const PiHockeyBold = createWerkIcon('info');
const PiSoccerBallBold = createWerkIcon('sports_soccer');
const PiTennisBallBold = createWerkIcon('info');

/** The sports in the order the competitions page lists them. */
export const SPORT_ORDER: readonly SportKey[] = [
  'soccer',
  'basketball',
  'football',
  'racing',
  'mma',
  'tennis',
  'hockey',
  'baseball',
];

const ICONS: Record<SportKey, IconType> = {
  soccer: PiSoccerBallBold,
  basketball: PiBasketballBold,
  football: PiFootballBold,
  hockey: PiHockeyBold,
  baseball: PiBaseballBold,
  racing: PiFlagCheckeredBold,
  tennis: PiTennisBallBold,
  mma: PiBoxingGloveBold,
};

export function sportName(sport: SportKey): string {
  switch (sport) {
    case 'soccer':
      return t`Football`;
    case 'basketball':
      return t`Basketball`;
    case 'football':
      return t`American football`;
    case 'hockey':
      return t`Ice hockey`;
    case 'baseball':
      return t`Baseball`;
    case 'racing':
      return t`Motor racing`;
    case 'tennis':
      return t`Tennis`;
    case 'mma':
      return t`Fighting`;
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
