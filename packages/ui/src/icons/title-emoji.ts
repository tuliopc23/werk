import type { WerkIconName } from './werk-icon';

/**
 * Semantic mapping from common server/catalog metadata emojis to crisp
 * Werk Material Symbols Rounded (weight 500) icons.
 */
const EMOJI_TO_ICON: ReadonlyArray<[RegExp, WerkIconName]> = [
  [/[\u{1F525}\u{1F336}]/u, 'local_fire_department'], // 🔥 🌶
  [/[\u{2B50}\u{1F31F}\u{1F4AB}\u{2728}]/u, 'star'], // ⭐ 🌟 💫 ✨
  [/[\u{1F3AC}\u{1F3A5}\u{1F39E}\u{1F37F}]/u, 'movie'], // 🎬 🎥 🎞 🍿
  [/[\u{1F4FA}\u{1F4FB}]/u, 'tv'], // 📺 📻
  [/[\u{1F3C6}\u{1F947}\u{1F3C5}\u{1F396}]/u, 'trophy'], // 🏆 🥇 🏅 🎖
  [/[\u{1F451}\u{1F48E}]/u, 'workspace_premium'], // 👑 💎
  [/\u{26BD}/u, 'sports_soccer'], // ⚽
  [/\u{1F3C0}/u, 'sports_basketball'], // 🏀
  [/\u{1F3C8}/u, 'sports_football'], // 🏈
  [/\u{1F3C9}/u, 'sports_rugby'], // 🏉
  [/\u{1F3D2}/u, 'sports_hockey'], // 🏒
  [/\u{26BE}/u, 'sports_baseball'], // ⚾
  [/\u{1F3BE}/u, 'sports_tennis'], // 🎾
  [/[\u{1F3CE}\u{1F3C1}]/u, 'sports_motorsports'], // 🏎 🏁
  [/[\u{1F94A}\u{1F94B}]/u, 'sports_mma'], // 🥊 🥋
  [/[\u{2764}\u{1F9E1}\u{1F49B}\u{1F49A}\u{1F499}\u{1F49C}\u{1F496}\u{1F497}\u{1F495}\u{1F498}]/u, 'favorite'], // ❤️ 💖 etc.
  [/[\u{1F680}\u{1F6F8}\u{1F47D}\u{1F916}]/u, 'rocket_launch'], // 🚀 🛸 👽 🤖
  [/[\u{1F3AD}\u{1F602}\u{1F923}\u{1F604}]/u, 'theater_comedy'], // 🎭 😂 🤣 😄
  [/[\u{1F47B}\u{1F480}\u{1F52A}\u{1F9DF}\u{1F383}]/u, 'bolt'], // 👻 💀 🔪 🧟 🎃
  [/[\u{1F3B5}\u{1F3B6}\u{1F3A7}\u{1F3A4}]/u, 'headphones'], // 🎵 🎶 🎧 🎤
  [/[\u{1F9D2}\u{1F476}\u{1F9F8}\u{1F388}]/u, 'child_care'], // 🧒 👶 🧸 🎈
  [/[\u{1F4DA}\u{1F4D6}\u{1F4F0}]/u, 'menu_book'], // 📚 📖 📰
  [/[\u{1F30D}\u{1F30E}\u{1F30F}\u{1F310}]/u, 'public'], // 🌍 🌎 🌏 🌐
  [/[\u{1F4CC}\u{1F4CD}\u{1F516}]/u, 'bookmark'], // 📌 📍 🔖
  [/[\u{23F1}\u{23F0}\u{1F552}\u{231B}\u{1F4C5}\u{1F4C6}]/u, 'calendar_today'], // ⏱ ⏰ 🕒 ⌛ 📅 📆
  [/[\u{1F50D}\u{1F50E}]/u, 'search'], // 🔍 🔎
  [/[\u{1F195}\u{1F4A5}\u{26A1}]/u, 'bolt'], // 🆕 💥 ⚡
  [/[\u{1F3AE}\u{1F579}]/u, 'extension'], // 🎮 🕹
];

/**
 * Matches Unicode emoji sequences (extended pictographics, regional flags,
 * keycap sequences, skin-tone modifiers, variation selectors, and ZWJ chains).
 */
const EMOJI_SEQ_RE =
  /(?:[\u{1F1E6}-\u{1F1FF}]{2}|[0-9#*]\uFE0F?\u20E3|\p{Extended_Pictographic}(?:\uFE0F|\uFE0E)?(?:[\u{1F3FB}-\u{1F3FF}])?(?:\u200D\p{Extended_Pictographic}(?:\uFE0F|\uFE0E)?(?:[\u{1F3FB}-\u{1F3FF}])?)*)/gu;

export interface ParsedTitleEmoji {
  icon?: WerkIconName;
  text: string;
}

/**
 * Strips raw OS emojis from server-provided titles (catalog rows, library
 * categories, playlists) and maps the first semantic emoji to a crisp
 * Werk Material Symbols Rounded icon.
 */
export function parseTitleEmoji(raw: string): ParsedTitleEmoji {
  if (!raw) return { text: '' };
  let icon: WerkIconName | undefined;
  const matches = raw.match(EMOJI_SEQ_RE);
  if (matches) {
    for (const seq of matches) {
      for (const [re, mapped] of EMOJI_TO_ICON) {
        if (re.test(seq)) {
          icon = mapped;
          break;
        }
      }
      if (icon) break;
    }
  }
  const cleaned = raw
    .replace(EMOJI_SEQ_RE, ' ')
    .replace(/[\uFE0E\uFE0F\u200D]/g, '')
    .replace(/\s{2,}/g, ' ')
    .trim();
  return {
    ...(icon ? { icon } : {}),
    text: cleaned || (icon ? '' : raw.trim()),
  };
}

/** Strips all Unicode emojis from a UI label without returning an icon. */
export function stripEmojis(raw: string): string {
  return parseTitleEmoji(raw).text;
}
