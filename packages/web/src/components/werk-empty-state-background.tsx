import React, { useId } from 'react';

export type WerkEmptyVariant =
  | 'aperture'
  | 'schematic'
  | 'ulm-grid'
  | 'corner-only';

export type WerkEmptySection =
  | 'library'
  | 'favourites'
  | 'movies'
  | 'shows'
  | 'sports'
  | 'live-tv'
  | 'calendar'
  | 'playlists'
  | 'downloads'
  | 'history';

export interface WerkEmptyStateBackgroundProps {
  /** Which branded empty-state watermark to display. */
  variant?: WerkEmptyVariant;
  /** Swaps the lower-left schematic corner glyph to match the active section. */
  section?: WerkEmptySection;
  /** Quiet status label (omit for sparse-grid backdrop only). */
  title?: string;
  /** Technical mono counter (e.g. "0 TITLES · STANDBY"). */
  meta?: string;
  /** Subtle breathing pulse on the single Signal Orange standby dot while fetching. */
  loading?: boolean;
  className?: string;
}

const SECTION_GLYPH: Record<WerkEmptySection, keyof typeof SCHEMATIC_GLYPHS> = {
  library: 'matrix-3x3',
  favourites: 'star-grid',
  movies: 'clapperboard',
  shows: 'tv-frame',
  sports: 'trophy',
  'live-tv': 'broadcast',
  calendar: 'calendar',
  playlists: 'playlist',
  downloads: 'download',
  history: 'history',
};

const SCHEMATIC_GLYPHS: Record<string, React.ReactNode> = {
  "broadcast": (
    <>
      <g id="glyph-broadcast">
    <circle cx="32" cy="32" r="5" stroke="currentColor" strokeWidth="1.5"/>
    <path d="M21 21 A16 16 0 0 0 21 43" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <path d="M43 21 A16 16 0 0 1 43 43" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <path d="M13 13 A27 27 0 0 0 13 51" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/>
    <path d="M51 13 A27 27 0 0 1 51 51" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round"/>
  </g>
    </>
  ),
  "calendar": (
    <>
      <g id="glyph-calendar">
    <rect x="10" y="15" width="44" height="39" rx="3" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="10" y1="26" x2="54" y2="26" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="22" y1="10" x2="22" y2="19" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="42" y1="10" x2="42" y2="19" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <circle cx="22" cy="36" r="2.2" fill="currentColor" stroke="none"/>
    <circle cx="32" cy="36" r="2.2" fill="currentColor" stroke="none"/>
    <circle cx="42" cy="36" r="2.5" fill="var(--werk-empty-accent, #E64415)" fillOpacity="1" stroke="none"/>
    <circle cx="22" cy="45" r="2.2" fill="currentColor" stroke="none"/>
    <circle cx="32" cy="45" r="2.2" fill="currentColor" stroke="none"/>
  </g>
    </>
  ),
  "clapperboard": (
    <>
      <g id="glyph-clapperboard">
    <rect x="9" y="23" width="46" height="31" rx="3" stroke="currentColor" strokeWidth="1.5"/>
    <path d="M9 23 L55 23 L52 13 L6 13 Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round"/>
    <line x1="20" y1="13" x2="15" y2="23" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="33" y1="13" x2="28" y2="23" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="46" y1="13" x2="41" y2="23" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="17" y1="35" x2="47" y2="35" stroke="currentColor" strokeWidth="1.2" strokeDasharray="3 3"/>
  </g>
    </>
  ),
  "download": (
    <>
      <g id="glyph-download">
    <line x1="32" y1="12" x2="32" y2="40" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <polyline points="21,30 32,41 43,30" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/>
    <path d="M12 44 V51 H52 V44" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/>
  </g>
    </>
  ),
  "history": (
    <>
      <g id="glyph-history">
    <circle cx="32" cy="32" r="21" stroke="currentColor" strokeWidth="1.5" strokeDasharray="106 26"/>
    <polyline points="32,20 32,32 41,37" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/>
    <polyline points="11,22 14,14 22,17" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/>
  </g>
    </>
  ),
  "matrix-3x3": (
    <>
      <g id="glyph-matrix-3x3">
    <circle cx="14" cy="14" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="32" cy="14" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="50" cy="14" r="4.5" fill="var(--werk-empty-accent, #E64415)" fillOpacity="1" stroke="none"/>
    <circle cx="14" cy="32" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="32" cy="32" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="50" cy="32" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="14" cy="50" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="32" cy="50" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="50" cy="50" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.5"/>
  </g>
    </>
  ),
  "mini-dial": (
    <>
      <g id="glyph-mini-dial">
    <circle cx="32" cy="34" r="18" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="32" cy="34" r="11" stroke="currentColor" strokeWidth="1.2" strokeDasharray="2 3"/>
    <line x1="32" y1="34" x2="23" y2="25" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <path d="M10 34 A22 22 0 0 1 54 34" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round"/>
    <circle cx="32" cy="12" r="2" fill="var(--werk-empty-accent, #E64415)" fillOpacity="1" stroke="none"/>
  </g>
    </>
  ),
  "pill-toggle": (
    <>
      <g id="glyph-pill-toggle">
    <rect x="6" y="18" width="52" height="28" rx="14" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="20" cy="32" r="9.5" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="44" cy="32" r="2.2" fill="currentColor" stroke="none"/>
  </g>
    </>
  ),
  "playlist": (
    <>
      <g id="glyph-playlist">
    <line x1="10" y1="18" x2="54" y2="18" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="10" y1="30" x2="42" y2="30" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="10" y1="42" x2="34" y2="42" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <polygon points="44,34 55,40.5 44,47" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round"/>
  </g>
    </>
  ),
  "star-grid": (
    <>
      <g id="glyph-star-grid">
    <circle cx="32" cy="32" r="20" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="32" y1="16" x2="32" y2="48" stroke="currentColor" strokeWidth="1.3"/>
    <line x1="16" y1="32" x2="48" y2="32" stroke="currentColor" strokeWidth="1.3"/>
    <line x1="21" y1="21" x2="43" y2="43" stroke="currentColor" strokeWidth="1.1"/>
    <line x1="43" y1="21" x2="21" y2="43" stroke="currentColor" strokeWidth="1.1"/>
    <circle cx="32" cy="32" r="4" fill="var(--werk-empty-accent, #E64415)" fillOpacity="1" stroke="none"/>
  </g>
    </>
  ),
  "trophy": (
    <>
      <g id="glyph-trophy">
    <path d="M20 12 H44 V26 C44 33 38.6 38 32 38 C25.4 38 20 33 20 26 Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round"/>
    <path d="M20 17 H12 V23 C12 27 15 30 20 30" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round"/>
    <path d="M44 17 H52 V23 C52 27 49 30 44 30" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round"/>
    <line x1="32" y1="38" x2="32" y2="50" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="21" y1="50" x2="43" y2="50" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
  </g>
    </>
  ),
  "tv-frame": (
    <>
      <g id="glyph-tv-frame">
    <rect x="8" y="14" width="48" height="32" rx="3" stroke="currentColor" strokeWidth="1.5"/>
    <line x1="22" y1="52" x2="42" y2="52" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
    <line x1="32" y1="46" x2="32" y2="52" stroke="currentColor" strokeWidth="1.5"/>
    <circle cx="48" cy="22" r="2" fill="var(--werk-empty-accent, #E64415)" fillOpacity="1" stroke="none"/>
  </g>
    </>
  ),
};

function ApertureSvg({ className }: { className?: string }) {
  const uid = useId();
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 1200 800"
      fill="none"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden="true"
      focusable="false"
      className={className}
    >
      <defs>
    <linearGradient id={`${uid}-ulm-vfade-adaptive`} x1="0" y1="40" x2="0" y2="760" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stopColor="currentColor" stopOpacity="0"/>
      <stop offset="18%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="82%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="100%" stopColor="currentColor" stopOpacity="0"/>
    </linearGradient>
  </defs>
  <g id="werk-ulm-columns">
    <line x1="240" y1="40" x2="240" y2="760" stroke={`url(#${uid}-ulm-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.0450"/>
    <line x1="420" y1="40" x2="420" y2="760" stroke={`url(#${uid}-ulm-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.0750"/>
    <line x1="600" y1="40" x2="600" y2="760" stroke={`url(#${uid}-ulm-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.0450"/>
    <line x1="780" y1="40" x2="780" y2="760" stroke={`url(#${uid}-ulm-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.0750"/>
    <line x1="960" y1="40" x2="960" y2="760" stroke={`url(#${uid}-ulm-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.0450"/>
  </g>
  <g id="werk-axis-ticks" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.1080">
    <circle cx="600.0" cy="92" r="10" fill="none"/>
    <circle cx="600.0" cy="92" r="1.8" fill="var(--werk-empty-accent, #E64415)" stroke="none" fillOpacity="0.289"/>
    <line x1="593.0" y1="690" x2="607.0" y2="690"/>
    <line x1="600.0" y1="683" x2="600.0" y2="697"/>
  </g>
  <g id="werk-perforated-matrix">
    <circle cx="600.0" cy="390.0" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.088"/>
    <circle cx="600.00" cy="354.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="631.18" cy="372.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="631.18" cy="408.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="600.00" cy="426.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="568.82" cy="408.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="568.82" cy="372.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0814"/>
    <circle cx="600.00" cy="318.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="636.00" cy="327.65" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="662.35" cy="354.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="672.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="662.35" cy="426.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="636.00" cy="452.35" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="600.00" cy="462.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="564.00" cy="452.35" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="537.65" cy="426.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="528.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="537.65" cy="354.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="564.00" cy="327.65" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0749"/>
    <circle cx="600.00" cy="282.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="636.94" cy="288.51" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="669.42" cy="307.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="706.36" cy="371.25" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="706.36" cy="408.75" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="693.53" cy="444.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="669.42" cy="472.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="636.94" cy="491.49" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="600.00" cy="498.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="563.06" cy="491.49" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="530.58" cy="472.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="506.47" cy="444.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="493.64" cy="408.75" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="493.64" cy="371.25" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="506.47" cy="336.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="530.58" cy="307.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="563.06" cy="288.51" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0683"/>
    <circle cx="600.00" cy="246.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="637.27" cy="250.91" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="672.00" cy="265.29" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="701.82" cy="288.18" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="724.71" cy="318.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="739.09" cy="352.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="744.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="739.09" cy="427.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="724.71" cy="462.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="701.82" cy="491.82" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="672.00" cy="514.71" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="637.27" cy="529.09" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="600.00" cy="534.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="562.73" cy="529.09" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="528.00" cy="514.71" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="498.18" cy="491.82" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="475.29" cy="462.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="460.91" cy="427.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="456.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="460.91" cy="352.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="475.29" cy="318.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="498.18" cy="288.18" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="528.00" cy="265.29" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="562.73" cy="250.91" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0617"/>
    <circle cx="600.00" cy="210.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="637.42" cy="213.93" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="673.21" cy="225.56" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="705.80" cy="244.38" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="733.77" cy="269.56" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="755.88" cy="300.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="771.19" cy="334.38" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="779.01" cy="371.18" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="779.01" cy="408.82" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="771.19" cy="445.62" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="755.88" cy="480.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="733.77" cy="510.44" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="705.80" cy="535.62" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="673.21" cy="554.44" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="637.42" cy="566.07" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="600.00" cy="570.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="562.58" cy="566.07" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="526.79" cy="554.44" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="494.20" cy="535.62" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="466.23" cy="510.44" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="444.12" cy="480.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="428.81" cy="445.62" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="420.99" cy="408.82" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="420.99" cy="371.18" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="428.81" cy="334.38" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="444.12" cy="300.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="466.23" cy="269.56" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="494.20" cy="244.38" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="526.79" cy="225.56" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="562.58" cy="213.93" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0551"/>
    <circle cx="600.00" cy="174.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="637.51" cy="177.28" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="673.88" cy="187.03" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="708.00" cy="202.94" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="738.84" cy="224.53" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="765.47" cy="251.16" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="787.06" cy="282.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="802.97" cy="316.12" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="812.72" cy="352.49" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="816.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="812.72" cy="427.51" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="802.97" cy="463.88" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="787.06" cy="498.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="765.47" cy="528.84" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="738.84" cy="555.47" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="708.00" cy="577.06" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="673.88" cy="592.97" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="637.51" cy="602.72" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="600.00" cy="606.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="562.49" cy="602.72" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="526.12" cy="592.97" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="492.00" cy="577.06" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="461.16" cy="555.47" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="434.53" cy="528.84" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="412.94" cy="498.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="397.03" cy="463.88" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="387.28" cy="427.51" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="384.00" cy="390.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="387.28" cy="352.49" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="397.03" cy="316.12" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="412.94" cy="282.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="434.53" cy="251.16" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="461.16" cy="224.53" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="492.00" cy="202.94" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="526.12" cy="187.03" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="562.49" cy="177.28" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0486"/>
    <circle cx="600.00" cy="138.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="637.56" cy="140.81" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="674.28" cy="149.20" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="709.34" cy="162.96" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="741.96" cy="181.79" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="771.40" cy="205.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="797.02" cy="232.88" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="818.24" cy="264.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="834.58" cy="297.93" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="845.68" cy="333.92" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="851.30" cy="371.17" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="851.30" cy="408.83" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="845.68" cy="446.08" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="834.58" cy="482.07" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="818.24" cy="516.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="797.02" cy="547.12" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="771.40" cy="574.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="741.96" cy="598.21" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="709.34" cy="617.04" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="674.28" cy="630.80" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="637.56" cy="639.19" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="600.00" cy="642.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="562.44" cy="639.19" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="525.72" cy="630.80" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="490.66" cy="617.04" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="458.04" cy="598.21" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="428.60" cy="574.73" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="402.98" cy="547.12" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="381.76" cy="516.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="365.42" cy="482.07" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="354.32" cy="446.08" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="348.70" cy="408.83" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="348.70" cy="371.17" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="354.32" cy="333.92" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="365.42" cy="297.93" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="381.76" cy="264.00" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="402.98" cy="232.88" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="428.60" cy="205.27" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="458.04" cy="181.79" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="490.66" cy="162.96" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="525.72" cy="149.20" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
    <circle cx="562.44" cy="140.81" r="5.4" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.042"/>
  </g>
  <g id="werk-standby-dot" className="werk-standby-dot">
    <circle cx="693.53" cy="336.00" r="11.5" fill="none" stroke="var(--werk-empty-accent, #E64415)" strokeWidth="0.9" strokeOpacity="0.18"/>
    <circle cx="693.53" cy="336.00" r="6.0" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.34"/>
  </g>
    </svg>
  );
}

function SchematicSvg({
  section,
  className,
}: {
  section?: WerkEmptySection;
  className?: string;
}) {
  const glyphKey = section ? SECTION_GLYPH[section] : 'clapperboard';
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 1200 800"
      fill="none"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden="true"
      focusable="false"
      className={className}
    >
      <g id="werk-calibration-crosshairs" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.9" strokeOpacity="0.0650">
    
    <line x1="352" y1="395.0" x2="568.0" y2="395.0"/>
    <line x1="632.0" y1="395.0" x2="848" y2="395.0"/>
    
    <line x1="600.0" y1="150" x2="600.0" y2="363.0"/>
    <line x1="600.0" y1="427.0" x2="600.0" y2="640"/>
  </g>

  <g id="werk-rotary-dial">
    
    <circle cx="600.0" cy="395.0" r="212" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.0" strokeOpacity="0.1000"/>
    <circle cx="600.0" cy="395.0" r="192" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.9" strokeOpacity="0.0650"/>
    <circle cx="600.0" cy="395.0" r="118" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.95" strokeOpacity="0.1000"/>
    <circle cx="600.0" cy="395.0" r="96" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.9" strokeOpacity="0.1000" strokeDasharray="4 4"/>
    <circle cx="600.0" cy="395.0" r="74" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.0" strokeOpacity="0.1450"/>
    <circle cx="600.0" cy="395.0" r="4.5" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.9" strokeOpacity="0.1450"/>

    
    <g id="werk-dial-ticks">
      <line x1="600.00" y1="239.00" x2="600.00" y2="213.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.4" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="617.87" y1="224.94" x2="619.02" y2="214.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="635.55" y1="227.74" x2="637.84" y2="216.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="652.84" y1="232.37" x2="656.24" y2="221.91" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="669.55" y1="238.78" x2="674.03" y2="228.73" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="682.00" y1="252.97" x2="691.00" y2="237.38" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="700.51" y1="256.66" x2="706.98" y2="247.76" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="714.42" y1="267.92" x2="721.78" y2="259.75" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="727.08" y1="280.58" x2="735.25" y2="273.22" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="738.34" y1="294.49" x2="747.24" y2="288.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="742.03" y1="313.00" x2="757.62" y2="304.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="756.22" y1="325.45" x2="766.27" y2="320.97" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="762.63" y1="342.16" x2="773.09" y2="338.76" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="767.26" y1="359.45" x2="778.02" y2="357.16" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="770.06" y1="377.13" x2="781.00" y2="375.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="756.00" y1="395.00" x2="782.00" y2="395.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.4" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="770.06" y1="412.87" x2="781.00" y2="414.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="767.26" y1="430.55" x2="778.02" y2="432.84" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="762.63" y1="447.84" x2="773.09" y2="451.24" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="756.22" y1="464.55" x2="766.27" y2="469.03" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="742.03" y1="477.00" x2="757.62" y2="486.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="738.34" y1="495.51" x2="747.24" y2="501.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="727.08" y1="509.42" x2="735.25" y2="516.78" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="714.42" y1="522.08" x2="721.78" y2="530.25" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="700.51" y1="533.34" x2="706.98" y2="542.24" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="682.00" y1="537.03" x2="691.00" y2="552.62" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="669.55" y1="551.22" x2="674.03" y2="561.27" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="652.84" y1="557.63" x2="656.24" y2="568.09" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="635.55" y1="562.26" x2="637.84" y2="573.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="617.87" y1="565.06" x2="619.02" y2="576.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="600.00" y1="551.00" x2="600.00" y2="577.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.4" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="582.13" y1="565.06" x2="580.98" y2="576.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="564.45" y1="562.26" x2="562.16" y2="573.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="547.16" y1="557.63" x2="543.76" y2="568.09" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="530.45" y1="551.22" x2="525.97" y2="561.27" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="518.00" y1="537.03" x2="509.00" y2="552.62" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="499.49" y1="533.34" x2="493.02" y2="542.24" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="485.58" y1="522.08" x2="478.22" y2="530.25" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="472.92" y1="509.42" x2="464.75" y2="516.78" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="461.66" y1="495.51" x2="452.76" y2="501.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="457.97" y1="477.00" x2="442.38" y2="486.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="443.78" y1="464.55" x2="433.73" y2="469.03" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="437.37" y1="447.84" x2="426.91" y2="451.24" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="432.74" y1="430.55" x2="421.98" y2="432.84" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="429.94" y1="412.87" x2="419.00" y2="414.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="444.00" y1="395.00" x2="418.00" y2="395.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.4" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="429.94" y1="377.13" x2="419.00" y2="375.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="432.74" y1="359.45" x2="421.98" y2="357.16" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="437.37" y1="342.16" x2="426.91" y2="338.76" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="443.78" y1="325.45" x2="433.73" y2="320.97" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="457.97" y1="313.00" x2="442.38" y2="304.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="461.66" y1="294.49" x2="452.76" y2="288.02" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="472.92" y1="280.58" x2="464.75" y2="273.22" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="485.58" y1="267.92" x2="478.22" y2="259.75" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="499.49" y1="256.66" x2="493.02" y2="247.76" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="518.00" y1="252.97" x2="509.00" y2="237.38" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.1450" strokeLinecap="round"/>
      <line x1="530.45" y1="238.78" x2="525.97" y2="228.73" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="547.16" y1="232.37" x2="543.76" y2="221.91" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="564.45" y1="227.74" x2="562.16" y2="216.98" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
      <line x1="582.13" y1="224.94" x2="580.98" y2="214.00" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="0.85" strokeOpacity="0.0650" strokeLinecap="round"/>
    </g>

    
    <line x1="600.0" y1="269.0" x2="600.0" y2="291.0" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.8" strokeOpacity="0.2030" strokeLinecap="round"/>

    
    <g id="werk-dial-indicator" className="werk-standby-dot">
      <circle cx="600.0" cy="311.0" r="9.5" stroke="var(--werk-empty-accent, #E64415)" strokeWidth="0.85" strokeOpacity="0.1710"/>
      <circle cx="600.0" cy="311.0" r="4.6" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.3800"/>
    </g>
  </g>

  <g id="floating-matrix-3x3" transform="translate(315, 190) scale(0.92)">
    <circle cx="14" cy="14" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="32" cy="14" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="50" cy="14" r="4.5" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.380" stroke="none"/>
    <circle cx="14" cy="32" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="32" cy="32" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="50" cy="32" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="14" cy="50" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="32" cy="50" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="50" cy="50" r="4.5" fill="none" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
  </g>
  <g id="floating-pill-toggle" transform="translate(825, 190) scale(0.92)">
    <rect x="6" y="18" width="52" height="28" rx="14" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="20" cy="32" r="9.5" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="44" cy="32" r="2.2" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.1150" stroke="none"/>
  </g>
  
      <g
        id="floating-section-glyph"
        transform="translate(315, 540) scale(0.92)"
      >
        {SCHEMATIC_GLYPHS[glyphKey] ?? SCHEMATIC_GLYPHS.clapperboard}
      </g>
      
  <g id="floating-mini-dial" transform="translate(825, 540) scale(0.92)">
    <circle cx="32" cy="34" r="18" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5"/>
    <circle cx="32" cy="34" r="11" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.2" strokeDasharray="2 3"/>
    <line x1="32" y1="34" x2="23" y2="25" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.5" strokeLinecap="round"/>
    <path d="M10 34 A22 22 0 0 1 54 34" stroke="var(--werk-empty-ink, currentColor)" strokeOpacity="0.1150" strokeWidth="1.2" strokeLinecap="round"/>
    <circle cx="32" cy="12" r="2" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.380" stroke="none"/>
  </g>
    </svg>
  );
}

function UlmGridSvg({ className }: { className?: string }) {
  const uid = useId();
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 1440 900"
      fill="none"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden="true"
      focusable="false"
      className={className}
    >
      <defs>
    <linearGradient id={`${uid}-full-vfade-adaptive`} x1="0" y1="0" x2="0" y2="900" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stopColor="currentColor" stopOpacity="0"/>
      <stop offset="15%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="88%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="100%" stopColor="currentColor" stopOpacity="0"/>
    </linearGradient>
    <linearGradient id={`${uid}-full-hfade-adaptive`} x1="0" y1="0" x2="1440" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stopColor="currentColor" stopOpacity="0"/>
      <stop offset="12%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="90%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="100%" stopColor="currentColor" stopOpacity="0"/>
    </linearGradient>
  </defs>

  <g id="werk-ulm-grid">
    <line x1="240" y1="0" x2="240" y2="900" stroke={`url(#${uid}-full-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="480" y1="0" x2="480" y2="900" stroke={`url(#${uid}-full-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="720" y1="0" x2="720" y2="900" stroke={`url(#${uid}-full-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="960" y1="0" x2="960" y2="900" stroke={`url(#${uid}-full-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="1200" y1="0" x2="1200" y2="900" stroke={`url(#${uid}-full-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="0" y1="225" x2="1440" y2="225" stroke={`url(#${uid}-full-hfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="0" y1="450" x2="1440" y2="450" stroke={`url(#${uid}-full-hfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="0" y1="675" x2="1440" y2="675" stroke={`url(#${uid}-full-hfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
  </g>

  <g id="werk-registration-crosshairs">
    <path d="M233 225 H247 M240 218 V232" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M233 450 H247 M240 443 V457" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M233 675 H247 M240 668 V682" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M473 225 H487 M480 218 V232" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M473 450 H487 M480 443 V457" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M473 675 H487 M480 668 V682" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M713 225 H727 M720 218 V232" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M713 450 H727 M720 443 V457" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M713 675 H727 M720 668 V682" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M953 225 H967 M960 218 V232" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M953 450 H967 M960 443 V457" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M953 675 H967 M960 668 V682" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M1193 225 H1207 M1200 218 V232" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M1193 450 H1207 M1200 443 V457" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M1193 675 H1207 M1200 668 V682" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
  </g>

  <g id="werk-corner-matrix">
    <circle cx="960" cy="485" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="1155" cy="485" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="960" cy="680" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="1155" cy="680" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="1350" cy="680" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="960" cy="875" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="1155" cy="875" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="1350" cy="875" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
  </g>

  <g id="werk-matrix-active" className="werk-standby-dot">
    <circle cx="1350" cy="485" r="78" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.14"/>
    <circle cx="1350" cy="485" r="52" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0338"/>
    <circle cx="1350" cy="485" r="26" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.3"/>
  </g>

  <g id="werk-underline-echo">
    <line x1="1063" y1="680" x2="1247" y2="680" stroke="var(--werk-empty-accent, #E64415)" strokeWidth="1.5" strokeOpacity="0.26"/>
  </g>
    </svg>
  );
}

function CornerMatrixSvg({ className }: { className?: string }) {
  const uid = useId();
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 560 520"
      fill="none"
      preserveAspectRatio="xMaxYMax meet"
      aria-hidden="true"
      focusable="false"
      className={className}
    >
      <defs>
    <linearGradient id={`${uid}-corner-vfade-adaptive`} x1="0" y1="0" x2="0" y2="520" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stopColor="currentColor" stopOpacity="0"/>
      <stop offset="15%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="88%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="100%" stopColor="currentColor" stopOpacity="0"/>
    </linearGradient>
    <linearGradient id={`${uid}-corner-hfade-adaptive`} x1="0" y1="0" x2="560" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stopColor="currentColor" stopOpacity="0"/>
      <stop offset="12%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="90%" stopColor="currentColor" stopOpacity="1"/>
      <stop offset="100%" stopColor="currentColor" stopOpacity="0"/>
    </linearGradient>
  </defs>

  <g id="werk-ulm-grid">
    <line x1="110" y1="0" x2="110" y2="520" stroke={`url(#${uid}-corner-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="290" y1="0" x2="290" y2="520" stroke={`url(#${uid}-corner-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="470" y1="0" x2="470" y2="520" stroke={`url(#${uid}-corner-vfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="0" y1="125" x2="560" y2="125" stroke={`url(#${uid}-corner-hfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
    <line x1="0" y1="305" x2="560" y2="305" stroke={`url(#${uid}-corner-hfade-adaptive)`} strokeWidth="1" strokeOpacity="0.05"/>
  </g>

  <g id="werk-registration-crosshairs">
    <path d="M103 125 H117 M110 118 V132" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M103 305 H117 M110 298 V312" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M283 125 H297 M290 118 V132" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M283 305 H297 M290 298 V312" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M463 125 H477 M470 118 V132" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
    <path d="M463 305 H477 M470 298 V312" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1" strokeOpacity="0.12"/>
  </g>

  <g id="werk-corner-matrix">
    <circle cx="110" cy="125" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="290" cy="125" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="110" cy="305" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="290" cy="305" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="470" cy="305" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="110" cy="485" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="290" cy="485" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
    <circle cx="470" cy="485" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.052"/>
  </g>

  <g id="werk-matrix-active" className="werk-standby-dot">
    <circle cx="470" cy="125" r="76" stroke="var(--werk-empty-ink, currentColor)" strokeWidth="1.1" strokeOpacity="0.14"/>
    <circle cx="470" cy="125" r="50" fill="var(--werk-empty-ink, currentColor)" fillOpacity="0.0338"/>
    <circle cx="470" cy="125" r="25" fill="var(--werk-empty-accent, #E64415)" fillOpacity="0.3"/>
  </g>

  <g id="werk-underline-echo">
    <line x1="198" y1="305" x2="382" y2="305" stroke="var(--werk-empty-accent, #E64415)" strokeWidth="1.5" strokeOpacity="0.26"/>
  </g>
    </svg>
  );
}

export function WerkEmptyStateBackground({
  variant = 'aperture',
  section,
  title,
  meta,
  loading = false,
  className = '',
}: WerkEmptyStateBackgroundProps) {
  const isCorner = variant === 'corner-only';
  const artClass = isCorner
    ? 'werk-empty-canvas__art werk-empty-canvas__art--corner'
    : 'werk-empty-canvas__art';

  return (
    <div
      className={[
        'werk-empty-canvas',
        loading ? 'werk-empty-canvas--loading' : '',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      aria-hidden={!title && !meta}
    >
      {variant === 'schematic' ? (
        <SchematicSvg section={section} className={artClass} />
      ) : variant === 'ulm-grid' ? (
        <UlmGridSvg className={artClass} />
      ) : variant === 'corner-only' ? (
        <CornerMatrixSvg className={artClass} />
      ) : (
        <ApertureSvg className={artClass} />
      )}

      {(title || meta) && (
        <div className="werk-empty-canvas__caption" role={title ? 'status' : undefined}>
          {title && <p className="werk-empty-canvas__title">{title}</p>}
          {meta && <p className="werk-empty-canvas__meta">{meta}</p>}
        </div>
      )}
    </div>
  );
}
