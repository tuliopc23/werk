import React from 'react';
import { useServerInfo } from '@/lib/jellyfin/server-info';
import { CachedImage } from './cached-image';
import markDark from '@/assets/werk-mark-dark.svg';
import markLight from '@/assets/werk-mark-light.svg';
import wordmarkDark from '@/assets/werk-wordmark.svg';
import wordmarkLight from '@/assets/werk-wordmark-light.svg';

/** The configuration's logo, or the product's when it has none or it fails. */
export function BrandLogo({
  className,
  wordmark,
}: {
  className?: string;
  wordmark?: boolean;
}) {
  const { name, logo } = useServerInfo();
  const [failed, setFailed] = React.useState(false);
  React.useEffect(() => setFailed(false), [logo]);
  if (logo && !failed)
    return (
      <CachedImage
        data-ui="brand-logo"
        src={logo}
        alt={name ?? 'Werk'}
        onError={() => setFailed(true)}
        className={className}
      />
    );
  // Werk's own logo, one file for each theme; the stylesheet shows the right one.
  const [dark, light] = wordmark
    ? [wordmarkDark, wordmarkLight]
    : [markDark, markLight];
  return (
    <>
      <img
        data-ui="brand-logo"
        data-werk-logo="dark"
        src={dark}
        alt={name ?? 'Werk'}
        className={className}
      />
      <img
        data-ui="brand-logo"
        data-werk-logo="light"
        src={light}
        alt={name ?? 'Werk'}
        className={className}
      />
    </>
  );
}
