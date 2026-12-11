import React from 'react';
import { useServerInfo } from '@/lib/jellyfin/server-info';
import { CachedImage } from './cached-image';
import werkMark from '@/assets/werk-mark.svg';
import werkWordmark from '@/assets/werk-wordmark.svg';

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
  return (
    <CachedImage
      data-ui="brand-logo"
      src={logo && !failed ? logo : wordmark ? werkWordmark : werkMark}
      alt={name ?? 'Werk'}
      onError={() => setFailed(true)}
      className={className}
    />
  );
}
