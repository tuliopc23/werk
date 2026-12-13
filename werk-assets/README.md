# werk-assets

Official brand asset pack for **Werk** (Braun / HfG Ulm visual system).

## Contents

- `wordmark.svg` — Horizontal dark-mode lockup (transparent background). Complete mark: `WERK` wordmark (`#F3F2EE`), Signal Orange underline (`#E64415`), and 3×3 corner dot matrix. Use in app headers/sign-in.
- `wordmark-full.svg` — 1:1 square dark-mode master vector (`1024×1024` on `#141413`).
- `wordmark-light.svg` — Horizontal light-mode lockup (`#141413` wordmark on `#F3F2EE` surfaces).
- `favicon.svg` — Compact `64×64` browser favicon (3×3 dot matrix + signal bar on `#141413`).
- `icon-1024.png` — Flat `1024×1024` master app icon for generating webOS, Tizen, Android, and Desktop icon sizes.
- `tv-banner-1280x720.png` — `1280×720` Smart TV splash / launcher banner.
- `tokens.json` — Exact hex swatches, font families, weights, and radii.
- `fetch-fonts.sh` — Downloads static Latin WOFF2 files into `fonts/`.

## Fonts (Static WOFF2 for Older Smart TV Compatibility)

Install via pnpm (recommended — Rsbuild bundles the WOFF2 files cleanly into `dist-standalone`):

```bash
pnpm -F @aiostreams/web add @fontsource/familjen-grotesk @fontsource/host-grotesk @fontsource/fragment-mono
```

Import only the required static weights:

```ts
import '@fontsource/familjen-grotesk/600.css';
import '@fontsource/familjen-grotesk/700.css';
import '@fontsource/host-grotesk/400.css';
import '@fontsource/host-grotesk/500.css';
import '@fontsource/host-grotesk/600.css';
import '@fontsource/fragment-mono/400.css';
```

Or run `bash werk-assets/fetch-fonts.sh` to populate `werk-assets/fonts/*.woff2` for manual `@font-face` declarations.
