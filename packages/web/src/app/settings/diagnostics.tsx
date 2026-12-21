import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Button } from '@aiostreams/ui/button';
import { currentHost } from '@/lib/hosts';
import { artworkSupport } from '@/lib/artwork/shrink';
import { blockedReadCount } from '@/lib/artwork/reads';
import { useLive } from '@/lib/live-value';
import { caughtErrors } from '@/lib/perf/errors';
import { lastMeasure, perfTier, type PerfTier } from '@/lib/perf/tier';
import { useLastFailure } from '@/lib/playback/last-failure';
import {
  audioServiceReady,
  ensureAudioService,
} from '@/lib/hosts/tizen/audio-convert';
import { SettingsCard, SettingsRow } from './_components/settings-card';

function tierName(tier: PerfTier): string {
  if (tier === 'constrained') return t`Constrained`;
  if (tier === 'lite') return t`Lite`;
  return t`Full`;
}

const yesNo = (on: boolean) => (on ? t`Yes` : t`No`);

function measuredText(lostMs: number, at: number): string {
  const day = new Date(at).toLocaleDateString();
  return t`${lostMs} ms lost, ${day}`;
}

/**
 * What a TV's own page can tell about its speed and artwork, read on the TV
 * itself since its console can't be reached. Shown only on a TV.
 */
export function DiagnosticsSection() {
  const [, refresh] = React.useReducer((n: number) => n + 1, 0);
  const tier = useLive(perfTier);
  const errors = useLive(caughtErrors);
  const failure = useLastFailure();
  const host = currentHost();
  const art = artworkSupport();
  const measure = lastMeasure();
  const blocked = blockedReadCount();
  const version = host.system?.().version;
  return (
    <>
      <SettingsCard>
        <SettingsRow label={t`Platform`}>
          <span className="text-sm text-[--muted]">{host.name}</span>
        </SettingsRow>
        {host.name === 'tizen' && (
          <SettingsRow label={t`Tizen version`}>
            <span className="text-sm text-[--muted]">{version || '…'}</span>
          </SettingsRow>
        )}
        {host.name === 'tizen' && (
          <SettingsRow
            label={t`Audio service`}
            help={t`Converts DTS and TrueHD audio on this TV. Refresh checks it again.`}
          >
            <span className="text-sm text-[--muted]">
              {audioServiceReady() ? t`Running` : t`Not running`}
            </span>
          </SettingsRow>
        )}
        <SettingsRow
          label={t`Performance tier`}
          help={t`Constrained turns off hover previews, the background wash and most motion.`}
        >
          <span className="text-sm text-[--muted]">{tierName(tier)}</span>
        </SettingsRow>
        <SettingsRow label={t`Last slow measure`}>
          <span className="text-sm text-[--muted]">
            {measure ? measuredText(measure.lostMs, measure.at) : t`None`}
          </span>
        </SettingsRow>
        <SettingsRow
          label={t`Artwork worker`}
          help={t`Shrinks artwork to the size it is drawn at.`}
        >
          <span className="text-sm text-[--muted]">
            {yesNo(art.worker && art.offscreenCanvas && art.imageBitmap)}
          </span>
        </SettingsRow>
        <SettingsRow label={t`Artwork worker failed`}>
          <span className="text-sm text-[--muted]">{yesNo(art.failed)}</span>
        </SettingsRow>
        <SettingsRow
          label={t`Artwork blocked by CORS`}
          help={t`Images whose host sends no permission for this page, so they can't be read.`}
        >
          <span className="text-sm text-[--muted]">{blocked}</span>
        </SettingsRow>
        <SettingsRow label={t`Resize observer`}>
          <span className="text-sm text-[--muted]">
            {yesNo(typeof ResizeObserver === 'function')}
          </span>
        </SettingsRow>
        <SettingsRow label={t`Last playback failure`}>
          <span className="break-all text-sm text-[--muted]">
            {failure
              ? [
                  failure.message,
                  failure.container,
                  failure.video,
                  failure.audio,
                ]
                  .filter(Boolean)
                  .join(' · ')
              : t`None`}
          </span>
        </SettingsRow>
        {__LEGACY_TV__ && (
          <SettingsRow
            label={t`Legacy selector errors`}
            help={t`Selectors the old TV engine could not parse, kept instead of crashing.`}
          >
            <span className="break-all text-sm text-[--muted]">
              {(
                (window as unknown as { __werkCompatErrors?: string[] })
                  .__werkCompatErrors ?? []
              )
                .slice(-4)
                .join(' · ') || t`None`}
            </span>
          </SettingsRow>
        )}
        {__LEGACY_TV__ && (
          <SettingsRow
            label={t`Last keys (debug)`}
            help={t`The last remote keys and the focus they met. Set werk.debug in storage to keep them.`}
          >
            <span className="break-all text-sm text-[--muted]">
              {(window.__werkDebugKeys ?? [])
                .map((k) => `${k.input} on ${k.active}`)
                .join(' · ') || t`None`}
            </span>
          </SettingsRow>
        )}
        {__LEGACY_TV__ && (
          <SettingsRow label={t`Last file's tracks`}>
            <span className="break-all text-sm text-[--muted]">
              {(window as unknown as { __werkLastTracks?: string })
                .__werkLastTracks || t`None yet`}
            </span>
          </SettingsRow>
        )}
        <SettingsRow label={t`Refresh`} help={t`Reads the counts again.`}>
          <Button
            intent="gray-outline"
            className="w-full rounded-full sm:w-auto"
            onClick={() => {
              refresh();
              if (host.name === 'tizen')
                void ensureAudioService().then(() => refresh());
            }}
          >
            <Trans>Refresh</Trans>
          </Button>
        </SettingsRow>
      </SettingsCard>
      <SettingsCard name="errors" title={t`Recent errors`}>
        {errors.length === 0 ? (
          <SettingsRow label={t`None caught`}>
            <span className="text-sm text-[--muted]">{t`Nothing yet`}</span>
          </SettingsRow>
        ) : (
          errors.map((error) => (
            <SettingsRow
              key={`${error.at}-${error.message}`}
              label={new Date(error.at).toLocaleTimeString()}
            >
              <span className="break-all text-sm text-[--muted]">
                {error.message}
              </span>
            </SettingsRow>
          ))
        )}
      </SettingsCard>
    </>
  );
}
