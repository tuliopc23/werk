# Werk Landing Assets

Replace a file inside `src/assets/` with the same name and the next build automatically generates responsive AVIF and WebP variants.

## Sound signature (`public/sound/`)
Copied from `packages/web/werk-sound/`:
- `werk-chime.mp3` — main intro signature scored to the 3×3 dot matrix → `WERK` rise → signal orange bar animation.
- `werk-stinger.mp3` — short gesture fallback when browsers block autoplay before the first tap or key press.

## Hardware device frames (`src/components/stage/DeviceFrame.astro`)
Replaces the old flat rectangle with four physical-bezel variants:
- `tv` — frameless 16:9 4K OLED bezel with anodized rim and signal LED.
- `desktop` — minimal macOS window frame (`16:10`).
- `tablet` — landscape tablet frame (`4:3`).
- `phone` — titanium mobile frame (`9:19.2`).

## App screenshots (`src/assets/shots/`)
Use `scripts/prep-shot.sh <capture.png> <name> [crop]` with clean **2x Retina** captures (2400–2880px wide for TV/Desktop, 1170px+ for Phone). Never include notifications, chats, or private credentials.

| File | Current role | Recommended recapture |
|---|---|---|
| `home.jpg` | Hero TV frame & `/apps` phone preview | 2880×1620 dark + optional light capture |
| `sports.jpg` | Hero phone & Sports chapter | Crisp 2x Retina Sports Hub capture |
| `film.jpg` | Films & series chapter | Crisp 2x Retina Title Detail capture |
| `live.jpg` | Live TV & EPG chapter | Dense 2D guide with channel logos & progress |
| `subtitles.jpg` | Player / Subtitles chapter | Real player HUD with controls, trickplay & dual subtitles |
| `sports-lineups.jpg` | Available for future Sports Match Sheet | Clean 2x Retina capture |
| `sports-table.jpg` | Available for future Sports standings | Clean 2x Retina capture |
| `settings.jpg` | Available for Settings showcase | Clean 2x Retina capture |

## Backgrounds (`src/assets/bg/`)
Eight high-resolution JPEG backdrops (`wall`, `sports`, `film`, `tv`, `player`, `subtitles`, `plan-8k`, `plan-library`).
