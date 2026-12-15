import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { AnimatePresence, motion } from 'motion/react';
import { Button } from '@aiostreams/ui/button';
import { cn } from '@aiostreams/ui/core/styling';
import { LoadingSpinner } from '@aiostreams/ui/loading-spinner';
import { QrCode } from '@/features/party/qr-code';
import {
  AUTH_CARD,
  ErrorLine,
  FADE,
  LinkRow,
  RISE,
  Screen,
} from '@/app/sign-in/page';
import {
  formatPairCode,
  newPairCode,
  pairLink,
  pairPage,
  receivePairing,
  type Received,
} from '@/lib/pairing/client';
import { applyPairSettings } from '@/lib/pairing/settings';

/** Codes shown in a row before the screen stops asking the relay. */
const MAX_CODES = 3;

type Step =
  | { kind: 'waiting'; code: string; round: number }
  | { kind: 'confirm'; received: Received }
  | { kind: 'signing-in' }
  | { kind: 'idle'; error: string | null };

/**
 * A screen set up from a phone: a QR code to scan, or a code to type on the
 * phone's page. Whatever the phone sends is opened only with this code's key,
 * and the relay hands it over once.
 */
export function PairScreen({
  onPaired,
  onBack,
}: {
  /** The server this screen is on already. Not passed to the phone. */
  server?: string | null;
  /** Signs in with what came; a throw puts its message on this screen. */
  onPaired: (received: Received) => Promise<void>;
  onBack: () => void;
}) {
  const [step, setStep] = React.useState<Step>(() => ({
    kind: 'waiting',
    code: newPairCode(),
    round: 1,
  }));
  const paired = React.useRef(onPaired);
  paired.current = onPaired;

  const code = step.kind === 'waiting' ? step.code : null;
  const round = step.kind === 'waiting' ? step.round : 0;
  React.useEffect(() => {
    if (!code) return;
    const controller = new AbortController();
    void receivePairing(code, controller.signal).then(async (received) => {
      if (controller.signal.aborted) return;
      if (!received) {
        // Expired unseen: a new code, a few times, then stop asking.
        setStep(
          round < MAX_CODES
            ? { kind: 'waiting', code: newPairCode(), round: round + 1 }
            : { kind: 'idle', error: null }
        );
        return;
      }
      // Nothing signs in until someone at this screen says it is theirs.
      setStep({ kind: 'confirm', received });
    });
    return () => controller.abort();
  }, [code, round]);

  const confirm = async (received: Received) => {
    setStep({ kind: 'signing-in' });
    try {
      const { settings } = received.payload;
      if (settings) applyPairSettings(settings);
      await paired.current(received);
    } catch (err) {
      setStep({
        kind: 'idle',
        error: (err as Error | undefined)?.message || t`Sign in failed`,
      });
    }
  };
  const decline = (received: Received) => {
    void received.report(false);
    setStep({ kind: 'idle', error: t`Sign-in turned down on this screen.` });
  };

  const restart = () =>
    setStep({ kind: 'waiting', code: newPairCode(), round: 1 });
  const page = pairPage() ?? '';
  const shortPage = page.replace(/^https?:\/\//, '');

  return (
    <Screen name="pair">
      <motion.div
        {...RISE}
        data-ui="auth-card"
        className={cn(AUTH_CARD, 'max-w-md text-center')}
      >
        <div className="space-y-1">
          <h1 data-ui="page-title" className="text-xl font-semibold">
            <Trans>Set up with your phone</Trans>
          </h1>
          <p className="text-sm text-[--muted]">
            <Trans>
              Scan the code with your phone's camera, then sign in there. Your
              password goes straight to this screen, sealed with the code.
            </Trans>
          </p>
        </div>
        <AnimatePresence mode="wait" initial={false}>
          {step.kind === 'waiting' ? (
            <motion.div key={step.code} {...FADE} className="space-y-4">
              <QrCode
                text={pairLink(step.code)}
                label={t`QR code to set up this screen`}
                className="mx-auto aspect-square w-52 rounded-xl [html[data-tv]_&]:w-64"
              />
              <div className="space-y-1">
                <p className="text-sm text-[--muted]">
                  <Trans>
                    Or open {shortPage}/#/pair on your phone and enter
                  </Trans>
                </p>
                <p
                  data-ui="pair-code"
                  className="select-all font-mono text-3xl font-semibold tracking-[0.2em]"
                >
                  {formatPairCode(step.code)}
                </p>
              </div>
              <p
                className="flex items-center justify-center gap-2 text-sm text-[--muted]"
                aria-live="polite"
              >
                <LoadingSpinner className="size-4" />
                <Trans>Waiting for your phone…</Trans>
              </p>
            </motion.div>
          ) : step.kind === 'confirm' ? (
            <ConfirmStep
              key="confirm"
              received={step.received}
              onConfirm={() => void confirm(step.received)}
              onDecline={() => decline(step.received)}
            />
          ) : step.kind === 'signing-in' ? (
            <motion.div
              key="signing-in"
              {...FADE}
              className="flex h-40 flex-col items-center justify-center gap-3"
              aria-live="polite"
            >
              <LoadingSpinner />
              <p className="text-sm text-[--muted]">
                <Trans>Signing in…</Trans>
              </p>
            </motion.div>
          ) : (
            <motion.div key="idle" {...FADE} className="space-y-4">
              <ErrorLine error={step.error} />
              {!step.error && (
                <p className="text-sm text-[--muted]">
                  <Trans>This code has expired.</Trans>
                </p>
              )}
              <Button
                intent="white"
                className="w-full rounded-full"
                onClick={restart}
                autoFocus
              >
                <Trans>New code</Trans>
              </Button>
            </motion.div>
          )}
        </AnimatePresence>
        <LinkRow links={[{ label: t`Back`, onClick: onBack }]} />
      </motion.div>
    </Screen>
  );
}

function ConfirmStep({
  received,
  onConfirm,
  onDecline,
}: {
  received: Received;
  onConfirm: () => void;
  onDecline: () => void;
}) {
  const user = received.payload.username;
  const host = hostOf(received.payload.base);
  return (
    <motion.div {...FADE} data-ui="pair-confirm" className="space-y-4">
      <p className="text-base">
        <Trans>
          Sign in as <strong>{user}</strong> on <strong>{host}</strong>?
        </Trans>
      </p>
      <p className="text-sm text-[--muted]">
        <Trans>Only if you just sent this from your own phone.</Trans>
      </p>
      {received.payload.settings && (
        <p className="text-sm text-[--muted]">
          <Trans>Your phone's theme and playback settings come with it.</Trans>
        </p>
      )}
      <div className="flex gap-2" data-nav-row>
        <Button
          intent="white"
          className="flex-1 rounded-full"
          onClick={onConfirm}
          autoFocus
        >
          <Trans>Sign in</Trans>
        </Button>
        <Button
          intent="gray-subtle"
          className="flex-1 rounded-full"
          onClick={onDecline}
        >
          <Trans>Not me</Trans>
        </Button>
      </div>
    </motion.div>
  );
}

function hostOf(base: string): string {
  try {
    return new URL(base).host;
  } catch {
    return base;
  }
}
