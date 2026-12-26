import { settings, useSetting } from '@/lib/settings';
import type { Setting } from '@/lib/settings/store';

/** A list setting as a set of pinned entries. */
export function usePins(setting: Setting<readonly string[]>) {
  const [list, set] = useSetting(setting);
  return {
    list,
    has: (id: string) => list.includes(id),
    toggle: (id: string) =>
      set(list.includes(id) ? list.filter((x) => x !== id) : [...list, id]),
  };
}

export const useLeaguePins = () => usePins(settings.interface.sportsLeagues);
export const useSportPins = () => usePins(settings.interface.sportsPinnedSports);
export const useTeamPins = () => usePins(settings.interface.sportsTeams);
