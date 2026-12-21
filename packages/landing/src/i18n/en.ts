import type { Dict } from './index';

export const en: Dict = {
  htmlLang: 'en',
  meta: {
    home: [
      'Werk. Real television on every screen',
      'A proper app for live TV, films, series and sports. Dolby Vision, Atmos, a fast guide and native apps for Apple, Android and Smart TVs.',
    ],
    features: [
      'Werk Features: sports, guide, subtitles and more',
      'Inside Werk: Sports Center, in-player match sheet, spoiler-free mode, live channel guide, dual subtitles and QR phone pairing.',
    ],
    playback: [
      'Werk Playback: Dolby Vision, Atmos and failover',
      'Cinema-grade VOD and resilient live TV: HDR10+, Dolby Vision, Atmos, TrueHD, 1080i to 60p deinterlacing and staged auto-failover.',
    ],
    apps: [
      'Werk Apps: Apple, Android, Smart TVs and Desktop',
      'One cohesive app on every screen: iPhone, iPad, Mac, Apple TV, Android, Google TV, LG webOS, Samsung Tizen, Windows, Linux and Web.',
    ],
    roadmap: [
      'Werk Roadmap: shipping now and what comes next',
      'Track Werk development: native Apple and Android apps, Multiview, offline downloads, companion DVR, virtual channels and natural search.',
    ],
    connect: [
      'Connect to Werk: plans and guided setup',
      'Pick your plan, chat with us on WhatsApp and get everything ready to open on your TV, phone or computer.',
    ],
    terms: ['Terms of Use | Werk', 'Werk terms of use.'],
    privacy: ['Privacy Policy | Werk', 'How Werk handles your data.'],
    notfound: ['Page not found | Werk', 'This page does not exist.'],
  },
  nav: {
    home: 'Home',
    features: 'Features',
    playback: 'Playback',
    apps: 'Apps',
    roadmap: 'Roadmap',
    connect: 'Connect',
    cta: 'Get started',
    menu: 'Menu',
    lang: 'PT',
    themeToggle: 'Toggle light and dark theme',
    soundOn: 'Sound on',
    skipIntro: 'Skip intro',
    replayIntro: 'Replay intro with sound',
    swipeHint: 'Swipe sideways to inspect the full screen',
    terms: 'Terms',
    privacy: 'Privacy',
    legal: 'Legal',
    main: 'Primary navigation',
    footer: 'Footer',
  },
  hero: {
    title: ['Real television.', 'On every screen.'],
    lead: 'Werk turns your list into a precision media instrument: live sports, rich film pages, a snappy guide and apps tailored to every screen.',
    facts:
      'Apple, Android, LG webOS, Samsung Tizen, macOS, Windows, Linux and Web',
    primary: 'Start on WhatsApp',
    secondary: 'Explore apps',
    altTv:
      'Werk home screen on TV with featured title and Continue Watching row',
    altPhone: 'Werk on mobile with quick access to live matches and library',
  },
  ecoBar: {
    label: 'One experience. Every screen you own.',
    more: 'See all apps',
  },
  story: {
    label: 'How Werk works',
    skip: 'Skip to plans',
    chapters: [
      {
        id: 'sports',
        shot: 'sports',
        layout: 'right',
        title: 'Sports front and center.',
        claim:
          'Today’s match surfaces automatically with ranked feeds and zero score spoilers.',
        specs: [
          [
            'Live and upcoming',
            'Fixtures ordered by kickoff with your lead match pinned on top',
          ],
          [
            'One-tap feed swap',
            'Switch between HD, FHD and 4K feeds directly inside the player',
          ],
          [
            'Spoiler-free',
            'Mask scores across the app, widgets, Lock Screen and live alerts',
          ],
        ],
      },
      {
        id: 'films',
        shot: 'film',
        layout: 'left',
        title: 'Every film gets its proper page.',
        claim:
          'Synopsis, cast, ratings and direct control over quality and language.',
        specs: [
          [
            'Cinema picture',
            'HDR10+, Dolby Vision and HLG whenever the source supports it',
          ],
          [
            'Real audio',
            'Dolby Atmos, TrueHD and spatial output tuned to each device',
          ],
          ['Continuity', 'Resume from the exact second on another screen'],
        ],
      },
      {
        id: 'tv',
        shot: 'live',
        layout: 'right',
        title: 'Live TV that holds steady.',
        claim:
          'Fluid program guide and automatic backup switching when a feed stalls.',
        specs: [
          ['2D guide', 'Built for both D-pad remotes and touch navigation'],
          [
            'Silent recovery',
            'Holds the last decoded frame while reconnecting or switching feeds',
          ],
          [
            'Previous channel',
            'Jump back to your last channel with a single key',
          ],
        ],
      },
      {
        id: 'player',
        shot: 'subtitles',
        layout: 'left',
        title: 'Lights out. Just the frame.',
        claim:
          'Skip intro, dual subtitles, live sync controls and a gentle sleep timer.',
        specs: [
          [
            'Subtitles',
            'Styled ASS, PGS, dual tracks and OLED HDR luminance dimming',
          ],
          ['Chapters', 'Skip intro, recap and automatic next episode preload'],
          ['Sleep timer', 'Smooth audio fade-out with one-tap Undo'],
        ],
      },
    ],
  },
  craft: {
    title: 'Engineered to feel instant.',
    lead: 'Quiet precision you notice every time you press play.',
    cta: 'Open playback specs',
    items: [
      {
        icon: 'lightning',
        title: 'Sub-second zapping',
        body: 'Smart pre-connection warms up the channel while you highlight it in the guide.',
      },
      {
        icon: 'shield-check',
        title: '3-stage failover',
        body: 'Hard errors swap immediately. Short stalls reconnect holding the frame. Real drops rotate to backup.',
      },
      {
        icon: 'qr-code',
        title: 'QR phone pairing',
        body: 'Scan the code on your TV, confirm your name and sign in without typing a password on a remote.',
      },
      {
        icon: 'eye-slash',
        title: 'Spoiler Mode',
        body: 'Hide scores and match events inside the app, Lock Screen, widgets and macOS Menu Bar.',
      },
    ],
  },
  compare: {
    title: 'Plain list, or Werk.',
    lead: 'You feel the difference in the first ten seconds.',
    raw: 'Typical list app',
    werk: 'Werk',
    rows: [
      {
        label: 'Presentation',
        raw: 'Bare folders and cut-off names',
        werk: 'Covers, ratings, cast and light or dark themes',
      },
      {
        label: 'Sports',
        raw: 'Hunting channel by channel',
        werk: 'Dedicated Sports Center with in-player match sheet',
      },
      {
        label: 'Playback',
        raw: 'Basic player that stutters in 4K',
        werk: 'Dolby Vision, Atmos, dual subs and automatic failover',
      },
      {
        label: 'Setup',
        raw: 'Typing long links on a TV',
        werk: 'Scan a QR code with your phone and confirm',
      },
      {
        label: 'Devices',
        raw: 'A different clunky app per device',
        werk: 'One language across Apple, Android, Smart TV and Desktop',
      },
    ],
  },
  roadmapPreview: {
    title: 'What comes next.',
    lead: 'A clear path: native Apple and Android apps, Multiview and beyond.',
    cta: 'View full roadmap',
  },
  plans: {
    title: 'Plans',
    lead: 'Two simple ways to start.',
    note: 'Sample values. Final pricing is confirmed during onboarding.',
    items: [
      {
        name: '8K Channels',
        tag: 'Live TV and sports',
        price: '00',
        per: 'per month',
        blurb:
          'High-quality live channels ready for the guide and the Sports Center.',
        specs: [
          ['Channels', 'Live feeds with guide and automatic backups'],
          ['Sports', 'Dedicated hub with in-player match sheet'],
          ['Screens', 'TV, phone and desktop'],
        ],
        cta: 'Choose this plan',
      },
      {
        name: 'Curated Library',
        tag: 'Films and series',
        price: '00',
        per: 'per month',
        blurb:
          'Films and series with covers, ratings and subtitles set up for your household.',
        specs: [
          ['Quality', 'HDR, Dolby Vision and Atmos where available'],
          ['Languages', 'Audio and subtitle order tuned to you'],
          ['Setup', 'Guided onboarding with our team'],
        ],
        cta: 'Choose this plan',
      },
    ],
  },
  faq: {
    title: 'FAQ',
    items: [
      {
        q: 'Does it work with my existing IPTV list?',
        a: 'Yes. Werk turns your existing list into a structured library with a proper guide, Sports Center and a resilient player.',
      },
      {
        q: 'Do I have to type passwords on my Smart TV?',
        a: 'No. Scan the QR code shown on the TV with your phone and confirm your account in one tap.',
      },
      {
        q: 'What about App Store and Google Play apps?',
        a: 'Native apps for iPhone, iPad, Mac, Apple TV, Android and Android TV are actively built in Phase 1. Today you can already use Web, Desktop, direct Android APK, LG webOS and Samsung Tizen.',
      },
      {
        q: 'Are both Light and Dark modes supported?',
        a: 'Yes. Switch cleanly between Warm Carbon Dark, Warm Paper Light or System in both the app and this site.',
      },
      {
        q: 'Which Smart TVs are supported?',
        a: 'LG webOS (including 2020 sets), Samsung Tizen (including 2020 sets), Android TV, Google TV, NVIDIA Shield and Fire TV. Native Apple TV ships in Phase 1.',
      },
    ],
  },
  final: {
    line: 'Ready to see your TV differently?',
    cta: 'Start on WhatsApp',
    secondary: 'Browse apps',
  },
  footer: {
    line: 'A precision instrument for films, live TV and sports on every screen.',
    product: 'Product',
    platforms: 'Platforms',
    legal: 'Legal',
    copyright: 'All rights reserved.',
  },
  features: {
    title: 'Everything inside Werk.',
    lead: 'A straight-talking manual of the features that make everyday watching faster, sharper and calmer.',
    sections: [
      {
        id: 'sports',
        title: 'Sports Center',
        lead: 'Your teams pinned first. Today’s match with lineups, stats, standings and ranked feeds ready to play.',
        shot: 'sports',
        specs: [
          [
            'In-player match sheet',
            'Inspect events, stats, lineups and table without pausing the match',
          ],
          [
            'One-tap feed switcher',
            'Swap feeds by quality, language and live health right from the HUD',
          ],
          [
            'Accessible club colors',
            'Automatic contrast guard so two teams never blend together',
          ],
          [
            'Spoiler Mode',
            'Hide scores across the app, widgets and live alerts',
          ],
        ],
      },
      {
        id: 'catalog',
        title: 'Films, series and calendar',
        lead: 'Full artwork, cast, ratings, playable versions and release reminders sitting right beside your team’s fixtures.',
        shot: 'film',
        specs: [
          [
            'Smart play button',
            'Always names what plays next: Resume 41:20 or S2 E5',
          ],
          [
            'Unified calendar',
            'Film releases, episodes and fixtures in Month and Agenda views',
          ],
          [
            'Instant search',
            'Finds titles, channels and teams with diacritic-insensitive matching',
          ],
        ],
      },
      {
        id: 'guide',
        title: 'Live TV and 2D guide',
        lead: 'A guide built for remotes with favorites first, merged duplicate feeds and automatic dead-feed failover.',
        shot: 'live',
        specs: [
          [
            'Merged channels',
            'Backup feeds grouped under one clean channel entry',
          ],
          [
            'Quick shortcuts',
            'Jump to previous channel or check what is on now',
          ],
          [
            'Legacy TV friendly',
            'Lite performance tier keeps 2020 LG and Samsung sets responsive',
          ],
        ],
      },
      {
        id: 'subtitles',
        title: 'Subtitles, audio and themes',
        lead: 'Fine-grained control over languages, sync timing, appearance and light/dark themes across screens.',
        shot: 'subtitles',
        specs: [
          [
            'Dual subtitles',
            'Primary and secondary tracks simultaneously for language learning',
          ],
          [
            'HDR luminance dimming',
            'Caps white subtitle peak so captions never blind you in HDR',
          ],
          [
            'Clean settings',
            'Organized into Watching, Browsing, Look and feel, and App',
          ],
        ],
      },
    ],
  },
  playback: {
    title: 'Cinema fidelity. Live resilience.',
    lead: 'Separate tuned pipelines for VOD (reference quality) and Live TV (fast zapping and silent recovery).',
    vodTitle: 'Cinema pipeline (VOD)',
    vodLead:
      'Unlocks the ceiling of your display and sound system, from 4K OLED to Dolby Atmos soundbars.',
    vodSpecs: [
      [
        'HDR and Dolby Vision',
        'HDR10, HDR10+, HLG, Dolby Vision and AV1 10-bit with accurate tone mapping',
      ],
      [
        'Spatial audio',
        'Dolby Atmos, lossless object audio (TrueHD and DTS:X on supported builds) and night mode',
      ],
      [
        'Advanced subtitles',
        'Styled ASS, PGS, dual subtitles and built-in subtitle lookup',
      ],
      [
        'Segments and preload',
        'Skip intro and next episode pre-warmed 30 seconds before credits',
      ],
    ],
    liveTitle: 'Live TV and sports pipeline',
    liveLead:
      'Built to hold steady during live action and switch backups without a black flash.',
    liveSpecs: [
      [
        'Bob deinterlacing',
        '1080i broadcast converted cleanly to smooth 50p/59.94p sports motion',
      ],
      [
        'Drift recovery',
        'Silently catches up to the live edge after short network dips',
      ],
      [
        'Adaptive buffer',
        'Fast initial start that widens automatically when jitter spikes',
      ],
      [
        'Silent reconnect',
        'Holds the last decoded video frame while re-establishing the stream',
      ],
    ],
    hudTitle: 'Telemetry when you want it',
    hudLead:
      'Press Info on your remote or toggle the player menu to inspect live playback readouts in Diatype Mono.',
    hudToggleShow: 'Show panel',
    hudToggleHide: 'Hide panel',
    failoverTitle: '3-stage failover',
    failoverLead:
      'Select each stage to see how Werk responds when a live stream degrades.',
    failoverStages: [
      {
        id: '0',
        label: 'Stage 0 · 0ms',
        title: 'Terminal error (403 / 404 / 5xx)',
        body: 'Zero delay and zero black screen: immediately rotates to the next ranked healthy feed.',
        progress: '100%',
        color: 'var(--signal)',
      },
      {
        id: '1',
        label: 'Stage 1 · 3s',
        title: 'Silent in-place reconnect',
        body: 'Freezes the last decoded frame, shows a subtle amber status dot and reconnects quietly.',
        progress: '55%',
        color: 'var(--warn)',
      },
      {
        id: '2',
        label: 'Stage 2 · 6s',
        title: 'Backup rotation',
        body: 'Switches cleanly to the backup feed and places the stalled source on temporary cooldown.',
        progress: '82%',
        color: 'var(--ok)',
      },
    ],
  },
  apps: {
    title: 'One app. Every screen.',
    lead: 'Tailored to each platform: Liquid Glass on Apple, Material 3 Expressive on Android and dedicated 60fps builds on Smart TVs.',
    pairTitle: 'Pair your TV in seconds',
    pairLead:
      'Your phone handles setup. Scan the QR code on the TV, confirm your name and start watching.',
    pairSteps: [
      [
        'Open Werk on TV',
        'A QR code and short confirmation code appear on screen.',
      ],
      [
        'Scan with your phone',
        'Sign in safely and optionally carry over theme and playback settings.',
      ],
      [
        'Confirm and watch',
        'The TV verifies your name before signing in. One tap and you are in.',
      ],
    ],
    groups: [
      {
        id: 'apple',
        name: 'Apple',
        status: 'Native app in development (Phase 1)',
        statusTone: 'warn',
        summary:
          'iPhone, iPad, Mac and Apple TV crafted in native SwiftUI with Liquid Glass and deep OS integrations.',
        marks: ['apple', 'tvos', 'macos'],
        badges: [
          {
            mark: 'app-store',
            sub: 'Coming to',
            title: 'App Store',
            href: '/en/connect',
          },
          {
            mark: 'testflight',
            sub: 'Phase 1',
            title: 'TestFlight',
            href: '/en/roadmap',
          },
        ],
        bullets: [
          'Floating Liquid Glass chrome that keeps 4K HDR video unobstructed',
          'Live Activities on Lock Screen, Dynamic Island and macOS Menu Bar',
          'Siri, Spotlight semantic search and Apple TV Top Shelf',
          'Automatic HDR and frame-rate matching with HDMI 2.1 QMS awareness',
        ],
      },
      {
        id: 'android',
        name: 'Android and Android TV',
        status: 'Direct APK available · Play Store in Phase 1',
        statusTone: 'ok',
        summary:
          'Phones, tablets, foldables, Android TV, Google TV and NVIDIA Shield with Material 3 Expressive and dual playback engines.',
        marks: ['android', 'android-tv', 'google-tv'],
        badges: [
          {
            mark: 'direct-apk',
            sub: 'Available now',
            title: 'Direct APK',
            href: '/en/connect',
          },
          {
            mark: 'google-play',
            sub: 'Coming to',
            title: 'Google Play',
            href: '/en/roadmap',
          },
        ],
        bullets: [
          'Dual native engine with seamless fallback for complex ASS subtitles and exotic formats',
          'Google TV Watch Next rows and voice integration',
          'Live Updates for sports matches and automatic Picture-in-Picture',
          'Adaptive layouts for phones, foldables and tablets',
        ],
      },
      {
        id: 'tv',
        name: 'Smart TVs',
        status: 'Available now',
        statusTone: 'ok',
        summary:
          'Dedicated builds for LG webOS, Samsung Tizen (including 2020 sets) and Fire TV with a locked 60fps lite mode.',
        marks: ['webos', 'tizen', 'fire-tv'],
        badges: [
          {
            mark: 'webos',
            sub: '.ipk package',
            title: 'LG webOS',
            href: '/en/connect',
          },
          {
            mark: 'tizen',
            sub: '.wgt package',
            title: 'Samsung Tizen',
            href: '/en/connect',
          },
        ],
        bullets: [
          'Validated compatibility across LG and Samsung TVs from 2020 onward',
          'Clean reconciliation between D-pad navigation and LG Magic Remote pointer',
          'Hardware remote keys for Channel, Info, Spoiler Mode and Feed Switcher',
          'Fire OS covered by Android APK; newer Fire TV devices via Web app',
        ],
      },
      {
        id: 'desktop',
        name: 'Desktop and Web',
        status: 'Available now',
        statusTone: 'ok',
        summary:
          'Native desktop shells for macOS, Windows and Linux with hardware decoding, plus Web/PWA for Safari.',
        marks: ['macos', 'windows', 'linux', 'web'],
        badges: [
          {
            mark: 'web',
            sub: 'Instant access',
            title: 'Web and Safari',
            href: '/en/connect',
          },
        ],
        bullets: [
          'macOS Metal hardware playback with refined upscaling for film and animation',
          'iPhone and iPad supported today via Safari (Add to Home Screen)',
          'Full keyboard shortcuts and instant local search',
          'Synchronized Warm Carbon Dark and Warm Paper Light themes',
        ],
      },
    ],
  },
  roadmap: {
    title: 'Werk Roadmap.',
    lead: 'No vague promises. Here is what ships today, what lands in Phase 1 and what arrives in Phase 2.',
    phases: [
      {
        badge: 'Shipping now',
        tone: 'ok',
        title: 'Cross-screen foundation',
        items: [
          {
            t: 'Unified player and library',
            d: 'Customizable home rows, search, calendar, artwork, ratings and resume state.',
          },
          {
            t: 'Sports Center v1',
            d: 'Dedicated tab with live fixtures, pinned teams, lineups, standings and Spoiler Mode.',
          },
          {
            t: 'Live TV with merged channels',
            d: 'Favorites first, previous channel and automatic backup failover.',
          },
          {
            t: 'Web, Desktop, Android, LG and Samsung',
            d: 'Including lite builds verified for 2020 Smart TVs.',
          },
          {
            t: 'QR phone pairing',
            d: 'Sign in on any TV from your phone without typing passwords.',
          },
        ],
      },
      {
        badge: 'Phase 1 · In build',
        tone: 'warn',
        title: 'Native flagships and speed',
        items: [
          {
            t: 'Werk Apple Native',
            d: 'iOS, iPadOS, tvOS and macOS with SwiftUI, Liquid Glass, Live Activities and Top Shelf.',
          },
          {
            t: 'Werk Android & TV Native',
            d: 'Compose and Compose for TV with dual native engines, Watch Next and Play Store release.',
          },
          {
            t: 'Virtualized 2D EPG at 60fps',
            d: 'Smooth scrolling across thousands of channels even on legacy TVs.',
          },
          {
            t: '3-stage failover',
            d: 'Instant hard-error swap, silent last-frame reconnect and backup rotation.',
          },
          {
            t: 'In-player match sheet',
            d: 'Live stats, events, lineups and one-tap feed swap without pausing video.',
          },
        ],
      },
      {
        badge: 'Phase 2 · Next',
        tone: 'signal',
        title: 'Spatial cinema and power features',
        items: [
          {
            t: 'visionOS',
            d: 'Dedicated spatial cinema experience for Apple Vision.',
          },
          {
            t: 'Multiview (2-Up, 1+2 and 2×2)',
            d: 'Watch up to four live matches at once with instant audio focus switching.',
          },
          {
            t: 'Offline downloads',
            d: 'Save films and episodes on iPhone, iPad, Mac, Android and tablets.',
          },
          {
            t: 'Companion DVR',
            d: 'Scheduled recordings with automatic overtime padding for live sports.',
          },
          {
            t: 'Virtual channels and Watch Party',
            d: 'Auto-generated 24/7 channels from your library and synced group sessions.',
          },
          {
            t: 'Natural-language search',
            d: 'Find films by mood, decade or runtime inside your local library.',
          },
        ],
      },
    ],
  },
  connect: {
    title: 'Get started with Werk.',
    lead: 'Choose your plan, message our team on WhatsApp and get set up on your TV, phone or computer.',
    stepsTitle: 'How it works',
    steps: [
      {
        t: 'Pick your plan',
        d: '8K Channels for live TV and sports, or Curated Library for films and series.',
      },
      {
        t: 'Message us',
        d: 'Ask any question and receive your setup details on WhatsApp.',
      },
      {
        t: 'Open and watch',
        d: 'Scan the QR code from your phone to sign in on your TV in seconds.',
      },
    ],
    optionsTitle: 'Available plans',
    devicesTitle: 'Works across your screens',
    helpCta: 'Chat on WhatsApp',
  },
  legal: {
    draft:
      'Temporary draft — final legal text will be published prior to public launch.',
    updated: 'Updated 2026',
    terms: {
      title: 'Terms of Use',
      lead: 'Provisional summary of terms for the Werk website and application.',
      sections: [
        'Werk is a source-agnostic media player. We do not bundle, host or distribute copyrighted media inside the app.',
        'Users are responsible for the sources, playlists and credentials they connect.',
        'Final subscription, support and cancellation terms will replace this draft before commercial launch.',
      ],
    },
    privacy: {
      title: 'Privacy Policy',
      lead: 'How Werk handles preferences, QR pairing and local storage.',
      sections: [
        'QR pairing uses end-to-end encryption between phone and TV; the relay never sees your code or credentials.',
        'Theme, language and playback history stay primarily on your device.',
        'The complete privacy and retention policy will be published prior to commercial launch.',
      ],
    },
  },
  notfound: {
    title: 'Page not found.',
    lead: 'The address you opened does not exist or has moved.',
    home: 'Back to home',
    apps: 'Explore apps',
  },
  demos: {
    spoilerTitle: 'Spoiler Mode',
    spoilerOn: 'Enable spoiler-free',
    spoilerOff: 'Reveal score',
    spoilerLive: "LIVE · 68'",
    spoilerMasked: 'ARS v MCI · Live',
  },
};
