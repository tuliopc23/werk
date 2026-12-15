import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { AnimatePresence, motion } from 'motion/react';
import { Button } from '@aiostreams/ui/button';
import { TextInput } from '@aiostreams/ui/text-input';
import { PasswordInput } from '@aiostreams/ui/password-input';
import { Checkbox } from '@aiostreams/ui/checkbox';
import { LoadingSpinner } from '@aiostreams/ui/loading-spinner';
import {
  AUTH_CARD,
  ErrorLine,
  FADE,
  RISE,
  Screen,
  useShake,
} from '@/app/sign-in/page';
import {
  ConnectionError,
  JellyfinClient,
  JellyfinError,
} from '@/lib/jellyfin/client';
import type { AuthenticationResult } from '@/lib/jellyfin/types';
import { readPairSettings } from '@/lib/pairing/settings';
import { findServer } from '@/lib/jellyfin/servers';
import {
  canPair,
  followPairing,
  formatPairCode,
  normalisePairCode,
  readPairLink,
  sendPairing,
} from '@/lib/pairing/client';
import type { PairPayload, PairState } from '@/lib/pairing/protocol';

type Stage =
  | { kind: 'form' }
  | { kind: 'sent'; state: PairState; code: string }
  | { kind: 'done' }
  | { kind: 'failed' };

/** A page served over https can't call a plain http server, so the screen checks it instead. */
const blockedHere = (address: string) =>
  window.location.protocol === 'https:' && /^http:\/\//i.test(address.trim());

/**
 * Checks the name and password where this phone can reach the server, then
 * ends the session it made: the phone only vouches, the screen signs in.
 */
async function checkSignIn(
  address: string,
  username: string,
  password: string
): Promise<Pick<PairPayload, 'base' | 'name' | 'logo'>> {
  let server: Pick<PairPayload, 'base' | 'name' | 'logo'>;
  try {
    server = await findServer(address);
  } catch (err) {
    if (blockedHere(address))
      return { base: address.trim().replace(/\/+$/, ''), name: '', logo: null };
    throw err;
  }
  let auth: AuthenticationResult;
  try {
    auth = await new JellyfinClient(server.base).post<AuthenticationResult>(
      '/Users/AuthenticateByName',
      { Username: username, Pw: password }
    );
  } catch (err) {
    if (err instanceof JellyfinError && err.status === 401)
      throw new Error(t`That did not match. Try again.`);
    if (err instanceof JellyfinError && err.status === 429)
      throw new Error(t`Too many tries. Wait a moment, then try again.`);
    // Unreachable from the phone: the screen finds out for itself.
    if (err instanceof ConnectionError) return server;
    throw err;
  }
  if (auth.AccessToken)
    void new JellyfinClient(server.base, auth.AccessToken)
      .post('/Sessions/Logout')
      .catch(() => undefined);
  return server;
}

/** The phone's half: opened from the screen's QR code, or by typing its code. */
export function PairPhonePage() {
  const linked = React.useMemo(() => readPairLink(window.location.hash), []);
  const [code, setCode] = React.useState(
    linked.code ? formatPairCode(linked.code) : ''
  );
  const [address, setAddress] = React.useState('');
  const [username, setUsername] = React.useState('');
  const [password, setPassword] = React.useState('');
  const [copy, setCopy] = React.useState(false);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [stage, setStage] = React.useState<Stage>({ kind: 'form' });
  const [scope, shake] = useShake<HTMLFormElement>();

  React.useEffect(() => {
    document.title = t`Set up a screen`;
  }, []);

  const sentCode = stage.kind === 'sent' ? stage.code : null;
  React.useEffect(() => {
    if (!sentCode) return;
    const controller = new AbortController();
    void followPairing(
      sentCode,
      (state) => {
        if (state === 'signed-in') setStage({ kind: 'done' });
        else if (state === 'failed') setStage({ kind: 'failed' });
        else setStage({ kind: 'sent', state, code: sentCode });
      },
      controller.signal
    );
    return () => controller.abort();
  }, [sentCode]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const normal = normalisePairCode(code);
    if (!normal) {
      setError(t`That code is not complete. It has 10 letters and numbers.`);
      return shake();
    }
    setBusy(true);
    setError(null);
    try {
      const server = await checkSignIn(address, username, password);
      const result = await sendPairing(normal, {
        v: 1,
        ...server,
        username,
        password,
        ...(copy && { settings: readPairSettings() }),
      });
      if (result === 'sent') {
        setPassword('');
        setStage({ kind: 'sent', state: 'waiting', code: normal });
      } else {
        setError(
          result === 'used'
            ? t`That code was already used, possibly by someone else. Show a new one on your screen.`
            : t`Can't reach the setup service. Check your connection and try again.`
        );
        shake();
      }
    } catch (err) {
      setError((err as Error).message || t`Sign in failed`);
      shake();
    } finally {
      setBusy(false);
    }
  };

  if (!canPair())
    return (
      <Screen name="pair-phone">
        <motion.div {...RISE} data-ui="auth-card" className={AUTH_CARD}>
          <p className="text-center text-sm text-[--muted]">
            <Trans>
              Setting up a screen from a phone isn't available here.
            </Trans>
          </p>
        </motion.div>
      </Screen>
    );

  return (
    <Screen name="pair-phone">
      <AnimatePresence mode="wait" initial={false}>
        {stage.kind === 'form' ? (
          <motion.form
            key="form"
            ref={scope}
            onSubmit={submit}
            {...RISE}
            data-ui="auth-card"
            className={AUTH_CARD}
          >
            <div className="space-y-1 text-center">
              <h1 data-ui="page-title" className="text-xl font-semibold">
                <Trans>Set up a screen</Trans>
              </h1>
              <p className="text-sm text-[--muted]">
                <Trans>
                  Sign in here and your screen signs in too. Your password is
                  sealed with the code and read once.
                </Trans>
              </p>
            </div>
            <TextInput
              label={t`Code on your screen`}
              value={code}
              onValueChange={(value) => setCode(value.toUpperCase())}
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
              className="font-mono tracking-[0.15em]"
              required
            />
            <p data-ui="pair-warning" className="text-xs text-[--muted]">
              <Trans>
                Only go on if this exact code is showing on your own screen
                right now. Whoever holds the screen with this code gets your
                sign-in.
              </Trans>
            </p>
            <TextInput
              label={t`Server address`}
              placeholder="https://media.example.com"
              value={address}
              onValueChange={setAddress}
              autoComplete="url"
              inputMode="url"
              spellCheck={false}
              autoFocus={!!linked.code}
              required
            />
            <TextInput
              label={t`Username`}
              value={username}
              onValueChange={setUsername}
              autoComplete="username"
              autoCapitalize="none"
              spellCheck={false}
            />
            <PasswordInput
              label={t`Password`}
              value={password}
              onValueChange={setPassword}
              autoComplete="current-password"
            />
            <Checkbox
              value={copy}
              onValueChange={(value) => setCopy(value === true)}
              label={t`Also copy this phone's theme and playback settings`}
            />
            <ErrorLine error={error} />
            <Button
              type="submit"
              intent="white"
              className="w-full rounded-full"
              loading={busy}
            >
              <Trans>Sign in on my screen</Trans>
            </Button>
          </motion.form>
        ) : (
          <motion.div
            key={stage.kind}
            {...FADE}
            data-ui="auth-card"
            className={`${AUTH_CARD} text-center`}
            aria-live="polite"
          >
            {stage.kind === 'sent' ? (
              <>
                <LoadingSpinner className="mx-auto" />
                <p className="text-sm text-[--muted]">
                  {stage.state === 'taken' ? (
                    <Trans>Your screen is signing in…</Trans>
                  ) : (
                    <Trans>Sent. Waiting for your screen…</Trans>
                  )}
                </p>
              </>
            ) : stage.kind === 'done' ? (
              <>
                <h1 className="text-xl font-semibold">
                  <Trans>Your screen is signed in</Trans>
                </h1>
                <p className="text-sm text-[--muted]">
                  <Trans>You can close this page.</Trans>
                </p>
              </>
            ) : (
              <>
                <h1 className="text-xl font-semibold">
                  <Trans>Your screen could not sign in</Trans>
                </h1>
                <p className="text-sm text-[--muted]">
                  <Trans>
                    Check the server, name and password, then show a new code on
                    your screen and try again.
                  </Trans>
                </p>
                <Button
                  intent="white"
                  className="w-full rounded-full"
                  onClick={() => {
                    setCode('');
                    setStage({ kind: 'form' });
                  }}
                >
                  <Trans>Try again</Trans>
                </Button>
              </>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </Screen>
  );
}
