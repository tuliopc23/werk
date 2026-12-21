import type { PageId } from './routes';
import { pt } from './pt';
import { en } from './en';

export type Lang = 'pt' | 'en';
export type ShotId =
  | 'home'
  | 'sports'
  | 'film'
  | 'live'
  | 'subtitles'
  | 'settings'
  | 'sports-lineups'
  | 'sports-table';
export type BgId =
  | 'wall'
  | 'sports'
  | 'film'
  | 'tv'
  | 'player'
  | 'subtitles'
  | 'plan-8k'
  | 'plan-library';
export type SpecPair = [string, string];

export const CTA_HREF = 'https://wa.me/0000000000';

export const bgFor: Record<ShotId, BgId> = {
  home: 'wall',
  sports: 'sports',
  film: 'film',
  live: 'tv',
  subtitles: 'subtitles',
  settings: 'subtitles',
  'sports-lineups': 'sports',
  'sports-table': 'sports',
};

export type Dict = {
  htmlLang: string;
  meta: Record<PageId, [string, string]>;
  nav: {
    home: string;
    features: string;
    playback: string;
    apps: string;
    roadmap: string;
    connect: string;
    cta: string;
    menu: string;
    lang: string;
    themeToggle: string;
    soundOn: string;
    skipIntro: string;
    replayIntro: string;
    swipeHint: string;
    terms: string;
    privacy: string;
    legal: string;
    main: string;
    footer: string;
  };
  hero: {
    title: [string, string];
    lead: string;
    facts: string;
    primary: string;
    secondary: string;
    altTv: string;
    altPhone: string;
  };
  ecoBar: { label: string; more: string };
  story: {
    label: string;
    skip: string;
    chapters: {
      id: string;
      shot: ShotId;
      layout: 'right' | 'left';
      title: string;
      claim: string;
      specs: SpecPair[];
    }[];
  };
  craft: {
    title: string;
    lead: string;
    cta: string;
    items: { icon: string; title: string; body: string }[];
  };
  compare: {
    title: string;
    lead: string;
    raw: string;
    werk: string;
    rows: { label: string; raw: string; werk: string }[];
  };
  roadmapPreview: { title: string; lead: string; cta: string };
  plans: {
    title: string;
    lead: string;
    note: string;
    items: {
      name: string;
      tag: string;
      price: string;
      per: string;
      blurb: string;
      specs: SpecPair[];
      cta: string;
    }[];
  };
  faq: { title: string; items: { q: string; a: string }[] };
  final: { line: string; cta: string; secondary: string };
  footer: {
    line: string;
    product: string;
    platforms: string;
    legal: string;
    copyright: string;
  };
  features: {
    title: string;
    lead: string;
    sections: {
      id: string;
      title: string;
      lead: string;
      shot: ShotId;
      specs: SpecPair[];
    }[];
  };
  playback: {
    title: string;
    lead: string;
    vodTitle: string;
    vodLead: string;
    vodSpecs: SpecPair[];
    liveTitle: string;
    liveLead: string;
    liveSpecs: SpecPair[];
    hudTitle: string;
    hudLead: string;
    hudToggleShow: string;
    hudToggleHide: string;
    failoverTitle: string;
    failoverLead: string;
    failoverStages: {
      id: string;
      label: string;
      title: string;
      body: string;
      progress: string;
      color: string;
    }[];
  };
  apps: {
    title: string;
    lead: string;
    pairTitle: string;
    pairLead: string;
    pairSteps: [string, string][];
    groups: {
      id: string;
      name: string;
      status: string;
      statusTone: 'ok' | 'warn';
      summary: string;
      marks: string[];
      badges: { mark: string; sub: string; title: string; href: string }[];
      bullets: string[];
    }[];
  };
  roadmap: {
    title: string;
    lead: string;
    phases: {
      badge: string;
      tone: 'ok' | 'warn' | 'signal';
      title: string;
      items: { t: string; d: string }[];
    }[];
  };
  connect: {
    title: string;
    lead: string;
    stepsTitle: string;
    steps: { t: string; d: string }[];
    optionsTitle: string;
    devicesTitle: string;
    helpCta: string;
  };
  legal: {
    draft: string;
    updated: string;
    terms: { title: string; lead: string; sections: string[] };
    privacy: { title: string; lead: string; sections: string[] };
  };
  notfound: { title: string; lead: string; home: string; apps: string };
  demos: {
    spoilerTitle: string;
    spoilerOn: string;
    spoilerOff: string;
    spoilerLive: string;
    spoilerMasked: string;
  };
};

export const dict: Record<Lang, Dict> = { pt, en };
