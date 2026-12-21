#!/usr/bin/env node
/**
 * Drives the web app as a Samsung TV runs it, to compare the native app against.
 *
 * Needs the standalone build served over HTTP (WEB_REF_APP) and a Chrome with
 * remote debugging (WEB_REF_DEBUG).
 *
 *   node scripts/web-ref.mjs sign-in <user.json>   # {"server","uuid","password"}
 *   node scripts/web-ref.mjs goto / wait 3000 key ArrowDown shot home.png
 *
 * Steps run in order: goto <path>, wait <ms>, key <name>, shot <file>, eval <js>.
 */
import fs from 'node:fs';

const DEBUG = process.env.WEB_REF_DEBUG ?? 'http://127.0.0.1:9333';
const APP = process.env.WEB_REF_APP ?? 'http://localhost:3112';

/** What the app asks of a Tizen TV before it treats the page as one. */
const TV = `
  window.tizen = {
    tvinputdevice: { getSupportedKeys: () => [], registerKey() {}, unregisterKey() {} },
    systeminfo: { getCapability: () => 'QN55Q60T' },
    application: { getCurrentApplication: () => ({ exit() {} }) },
  };
`;

/**
 * An AIOStreams server sends its own logo when the configuration has none, and
 * the app then shows that instead of Werk's. The reference is Werk's.
 */
const BRAND = `
  const fetched = window.fetch;
  window.fetch = async (...args) => {
    const response = await fetched(...args);
    if (!String(args[0]?.url ?? args[0]).includes('/System/Info/Public')) return response;
    const info = await response.clone().json();
    if (info.aiostreams?.logo?.endsWith('/logo.png')) info.aiostreams.logo = null;
    return new Response(JSON.stringify(info), response);
  };
`;

const KEYS = {
  ArrowLeft: 37,
  ArrowUp: 38,
  ArrowRight: 39,
  ArrowDown: 40,
  Enter: 13,
  Escape: 27,
  Backspace: 8,
};

async function connect() {
  const pages = await (await fetch(`${DEBUG}/json/list`)).json();
  const page =
    pages.find((p) => p.type === 'page') ??
    (await (await fetch(`${DEBUG}/json/new`, { method: 'PUT' })).json());
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  let next = 0;
  const waiting = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    waiting.get(message.id)?.(message);
    waiting.delete(message.id);
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++next;
      waiting.set(id, (m) =>
        m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)
      );
      socket.send(JSON.stringify({ id, method, params }));
    });
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', {
    width: 1280,
    height: 720,
    deviceScaleFactor: 1.5,
    mobile: false,
  });
  // A TV older than Tizen 6 has no prefers-color-scheme, which leaves it dark.
  await send('Emulation.setEmulatedMedia', {
    features: [
      { name: 'prefers-color-scheme', value: process.env.WEB_REF_THEME ?? 'dark' },
    ],
  });
  // Lasts as long as this connection, so it is set before every run.
  await send('Page.addScriptToEvaluateOnNewDocument', { source: TV });
  await send('Page.addScriptToEvaluateOnNewDocument', { source: BRAND });
  return { send, close: () => socket.close() };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function evaluate(tab, expression) {
  const { result, exceptionDetails } = await tab.send('Runtime.evaluate', {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
  return result.value;
}

async function press(tab, key) {
  const code = KEYS[key];
  if (!code) throw new Error(`Unknown key ${key}`);
  const event = { key, code: key, windowsVirtualKeyCode: code };
  await tab.send('Input.dispatchKeyEvent', {
    ...event,
    type: key === 'Enter' ? 'keyDown' : 'rawKeyDown',
    ...(key === 'Enter' && { text: '\r' }),
  });
  await tab.send('Input.dispatchKeyEvent', { ...event, type: 'keyUp' });
}

async function signIn(tab, file) {
  const { server, uuid, password } = JSON.parse(fs.readFileSync(file, 'utf8'));
  const base = `${server}/jellyfin`;
  const client = 'MediaBrowser Client="Werk Tizen", Device="Samsung TV", DeviceId="web-ref", Version="1.0.0"';
  const response = await fetch(`${base}/Users/AuthenticateByName`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: client },
    body: JSON.stringify({ Username: uuid, Pw: password }),
  });
  if (!response.ok) throw new Error(`Sign-in failed: ${response.status}`);
  const auth = await response.json();
  const storage = {
    'aiostreams-web-servers': [{ base, name: 'Werk', logo: null, lastUsed: Date.now() }],
    'aiostreams-web-server': base,
    jellyfin_credentials: {
      Servers: [
        {
          Id: auth.ServerId,
          ManualAddress: base,
          AccessToken: auth.AccessToken,
          UserId: auth.User.Id,
          DateLastAccessed: Date.now(),
          LastConnectionMode: 2,
        },
      ],
    },
  };
  await tab.send('Page.navigate', { url: APP });
  await sleep(1500);
  await evaluate(
    tab,
    Object.entries(storage)
      .map(([k, v]) => `localStorage.setItem(${JSON.stringify(k)}, ${JSON.stringify(JSON.stringify(v))})`)
      .join(';')
  );
  await tab.send('Page.navigate', { url: APP });
  await sleep(4000);
}

const tab = await connect();
const args = process.argv.slice(2);
while (args.length) {
  const step = args.shift();
  const value = args.shift();
  if (step === 'sign-in') await signIn(tab, value);
  else if (step === 'goto') {
    await tab.send('Page.navigate', { url: new URL(value, APP).href });
    await sleep(1500);
  } else if (step === 'wait') await sleep(Number(value));
  else if (step === 'key') {
    await press(tab, value);
    await sleep(450);
  } else if (step === 'eval') console.log(JSON.stringify(await evaluate(tab, value), null, 1));
  else if (step === 'shot') {
    const { data } = await tab.send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(value, Buffer.from(data, 'base64'));
    console.log(value);
  } else throw new Error(`Unknown step ${step}`);
}
tab.close();
