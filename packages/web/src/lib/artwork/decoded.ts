/**
 * Runs `then` once the image is decoded. On the legacy TV build decode can
 * never settle for large art, which left backgrounds hidden, so there it gives
 * up after 250 ms and shows the image as it is.
 */
export function whenDecoded(img: HTMLImageElement, then: () => void): void {
  let done = false;
  const go = () => {
    if (done) return;
    done = true;
    then();
  };
  if (__LEGACY_TV__) setTimeout(go, 250);
  img
    .decode()
    .catch(() => undefined)
    .then(go);
}
