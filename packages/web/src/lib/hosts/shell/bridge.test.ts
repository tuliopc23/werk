import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const packages = new URL('../../../../../', import.meta.url);

/** Runs a TV app's start script as its renderer does, and returns the page's window. */
function start(file: string, fill: Record<string, string>) {
  let script = readFileSync(new URL(file, packages), 'utf8');
  for (const [name, value] of Object.entries(fill))
    script = script.replaceAll(name, value);
  const window: Record<string, unknown> = {
    aiostreamsHost: { postMessage() {} },
  };
  runInNewContext(script, {
    window,
    performance,
    setTimeout() {},
    setInterval() {},
    clearInterval() {},
    addEventListener() {},
  });
  return window as { werkApp?: { protocol: number; platform: string } };
}

// The page looks for the bridge by this name alone; under another it runs as a plain browser.
test('the LG app puts its bridge where the page looks for it', () => {
  const { werkApp } = start('webos/app/start.js', {
    __APPINFO__: '{"version":"1.0.0"}',
    __OS_INFO__: '{"webos_release":"5.0.0"}',
  });
  assert.equal(werkApp?.protocol, 2);
  assert.equal(werkApp?.platform, 'webos');
});

test('the Samsung app puts its bridge where the page looks for it', () => {
  const { werkApp } = start('tizen/res/start.js', {
    __APP__: '{"version":"1.0.0"}',
  });
  assert.equal(werkApp?.protocol, 2);
  assert.equal(werkApp?.platform, 'tizen');
});
