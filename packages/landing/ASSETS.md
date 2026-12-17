# Pictures on the landing

Replace a file with the same name and the page picks it up on the next build. The build turns each one into AVIF and WebP in several widths, so keep the originals large.

## Backgrounds (`src/assets/bg/`), delivered

Eight generated pictures, 2720x1530 JPEG unless noted: `wall` (poster wall, 2513x1583), `sports`, `film` (mirrored so the figure stays left of the headline), `tv`, `player` (projector beam), `subtitles`, `plan-8k` (pixel grid) and `plan-library` (film-reel shelf). The left 45% and the bottom 35% stay quiet because the headline sits on the left and the app picture rises over the bottom. No violet, and no orange: the page owns `#E64415`.

## App pictures (`src/assets/shots/`)

Real captures of the app, 2400px wide JPEG, window buttons covered, rounded corners. Made with `scripts/prep-shot.sh <capture.png> <name> [crop]`. Look at every capture first: nothing private (notifications, chats) may be in it.

| File | Where |
|---|---|
| `home` | Hero, home screen |
| `sports`, `sports-lineups`, `sports-table` | Sports chapter; the pair sits under it on the features page |
| `film` | Films and series |
| `live` | Live TV (also stands in for the player) |
| `subtitles`, `settings` | Subtitles and settings |

## Still wanted

- **`player`**: a real capture of the player with its controls showing. Until it exists the player chapter uses `live`.
- Optional recaptures of `film`, `live`, `subtitles` and `settings` at the same retina size as `home`.

## To decide

The captures show third-party artwork (film posters, cast photos, team crests, a film still behind the match pages). That is the owner's call; nothing else in the site uses outside artwork.

## Share images (`public/og/`)

Six 1200x630 JPEGs (home, features and connect, in both languages), rendered from `src/pages/og-card/[id].astro`. Rebuild them with `pnpm og` (stop `pnpm dev` first: Astro 7 allows one dev server per project).
