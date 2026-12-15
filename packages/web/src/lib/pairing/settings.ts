/*
 * The phone's own settings a screen can take with its sign-in. Only the ones
 * kept on a device: the rest follow the account. Nothing secret.
 */
import { DIALOGUE_BOOSTS, QUALITIES, settings } from '@/lib/settings';
import { applyWerkTheme, savedWerkTheme } from '@/lib/werk-theme';
import type { PairSettings } from './protocol';

export function readPairSettings(): PairSettings {
  let sound = true;
  try {
    sound = localStorage.getItem('werk-sound') !== 'off';
  } catch {}
  return {
    theme: savedWerkTheme(),
    sound,
    quality: settings.player.quality.read(),
    back: settings.player.back.read(),
    dialogueBoost: settings.audio.dialogueBoost.read(),
    nightMode: settings.audio.nightMode.read(),
  };
}

/** Takes only values this app knows, as they came from another device. */
export function applyPairSettings(from: PairSettings) {
  const { theme, sound, quality, back, dialogueBoost, nightMode } = from;
  if (theme === 'system' || theme === 'light' || theme === 'dark')
    applyWerkTheme(theme);
  if (typeof sound === 'boolean') {
    try {
      localStorage.setItem('werk-sound', sound ? 'on' : 'off');
    } catch {}
  }
  if (QUALITIES.some((q) => q === quality))
    settings.player.quality.write(quality!);
  if (back === 'stop' || back === 'minimise') settings.player.back.write(back);
  if (DIALOGUE_BOOSTS.includes(dialogueBoost!))
    settings.audio.dialogueBoost.write(dialogueBoost!);
  if (typeof nightMode === 'boolean') settings.audio.nightMode.write(nightMode);
}
