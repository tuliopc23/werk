// Opening the playlists sheet, apart from the sheet so it loads when first used.
import { createLive, useLive } from '@/lib/live-value';
import type { BaseItemDto } from '@/lib/jellyfin/types';

interface Sheet {
  open: boolean;
  playlist?: string;
  adding: BaseItemDto[] | null;
}

const sheet = createLive<Sheet>({ open: false, adding: null });

export const setSheet = (next: Partial<Sheet>) =>
  sheet.set({ ...sheet.get(), ...next });

export const openPlaylists = (playlist?: string) =>
  setSheet({ open: true, playlist });

export const openAddToPlaylist = (items: BaseItemDto[]) =>
  setSheet({ adding: items });

export const useSheet = () => useLive(sheet);
