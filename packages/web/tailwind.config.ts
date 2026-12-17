import type { Config } from 'tailwindcss';
import preset from '@aiostreams/ui/tailwind-preset';

const config: Config = {
  presets: [preset],
  content: ['./src/**/*.{ts,tsx}', '../ui/src/**/*.{ts,tsx}'],
  // The preset keeps classes for the configure page's formatter preview, which this app has no use for.
  safelist: [],
};
export default config;
