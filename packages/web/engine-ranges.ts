/**
 * WebKit keeps downloading a response the page has stopped reading, and holds
 * what piles up in the page's memory. The engine asks for a file from a position
 * to its end and reads at the video's pace, so on a fast link an iPhone runs out
 * of memory within a minute or two of a large file. This has its reader ask for
 * a piece at a time there instead. Other engines slow the download themselves.
 */

/** The most that can pile up unread, per response. */
const PIECE = 8 * 1024 * 1024;

// A worker's navigator has no vendor; televisions name no Apple device.
const WEBKIT =
  '/(Macintosh|iPhone|iPad|iPod).*AppleWebKit/.test(navigator.userAgent)&&!/Chrome/.test(navigator.userAgent)';

/** The engine's files this changes, as their paths end. */
export const PATCHED_FILES = /(CustomDecode\.worker|EmbeddedPlayer)\.js$/;

/** Part of the files' address, as they are cached for a year under it. */
export const PATCH_NAME = 'ranges1';

export function boundRanges(code: string, file: string): string {
  const once = (
    text: string,
    pattern: RegExp,
    replace: (...found: string[]) => string
  ) => {
    const found = text.match(new RegExp(pattern.source, 'g'))?.length ?? 0;
    if (found !== 1)
      throw new Error(
        `${file}: the WebKit range patch matched ${found} places, not 1; the engine changed`
      );
    return text.replace(pattern, replace);
  };

  // The request: a piece, unless this host turned out to hide the range.
  let out = once(
    code,
    /Range:`bytes=\$\{(\w+)\.currentPos\}-`/,
    (_, worker) =>
      `Range:\`bytes=\${${worker}.currentPos}-\${!this.__open&&${WEBKIT}?${worker}.currentPos+${PIECE - 1}:""}\``
  );
  // Without Content-Range the reader takes a piece's length for the file's, so
  // such a host is asked the old way.
  out = once(
    out,
    /(\w+)\.redirected&&\(this\.rootPath=\1\.url,this\._redirectedUrl=\1\.url\);/,
    (all, response) =>
      `if(!this.__open&&${WEBKIT}&&${response}.status===206&&!${response}.headers.has("Content-Range")){this.__open=!0;${response}.body?.cancel().catch(()=>{});continue}${all}`
  );
  // A piece that ended short of the file's end is followed by the next one.
  return once(
    out,
    /if\((\w+)\.strictTarget\)\{if\(\1\.currentPos>(\w+)\)\{/,
    (_, worker, from) =>
      `if(${worker}.strictTarget||${worker}.currentPos>${from}&&${worker}.currentPos<this._orchestrator.fileSize){if(${worker}.currentPos>${from}){`
  );
}
