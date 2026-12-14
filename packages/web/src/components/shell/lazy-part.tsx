import React from 'react';
import { Trans } from '@lingui/react/macro';
import { Button } from '@aiostreams/ui/button';

/** A part of the app whose code loads when first shown, or ahead with `preload`. */
export function lazyPart<P extends object>(
  load: () => Promise<React.ComponentType<P>>
) {
  let loaded: React.ComponentType<P> | undefined;
  let pending: Promise<React.ComponentType<P>> | undefined;
  let shown: Promise<React.ComponentType<P>> | undefined;
  const fetch = () =>
    (pending ??= load().then(
      (component) => (loaded = component),
      (error) => {
        pending = undefined;
        throw error;
      }
    ));
  function Part(props: P) {
    // Once loaded it renders at once, so a page opens with its content.
    const Component =
      loaded ?? React.use((shown ??= fetch().catch(() => Unloaded<P>)));
    return <Component {...props} />;
  }
  return Object.assign(Part, {
    preload: () => fetch().then(() => {}),
  });
}

/** Its file is gone, as after an update, or the connection dropped. */
function Unloaded<P extends object>(_props: P) {
  return (
    <div className="flex min-h-[60vh] flex-col items-center justify-center gap-4 p-6 text-center">
      <p>
        <Trans>This page didn't load.</Trans>
      </p>
      <Button
        intent="white"
        className="rounded-full"
        onClick={() => location.reload()}
      >
        <Trans>Reload</Trans>
      </Button>
    </div>
  );
}
