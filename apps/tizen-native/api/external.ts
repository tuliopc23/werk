// What the web app says to servers without going through `JellyfinClient`.

export interface External {
  method: string;
  path: string;
  server: 'jellyfin' | 'community' | 'pairing' | 'party';
  /** The web file, and the names in it of the types sent and received. */
  from: string;
  query?: string[];
  body?: string;
  response?: string;
}

const community = 'lib/community/index.ts';
const pairing = 'lib/pairing/client.ts';

export const EXTERNAL: External[] = [
  { server: 'community', method: 'get', path: '/v1/items', from: community, query: ['kind', 'cursor', 'q', 'compat'], response: 'browseCommunity' },
  { server: 'community', method: 'post', path: '/v1/items/check', from: community, response: 'CheckResult' },
  { server: 'community', method: 'get', path: '/v1/payloads/{sha}', from: community },
  { server: 'community', method: 'post', path: '/v1/items/{id}/installs', from: community },
  { server: 'pairing', method: 'put', path: '/v1/{id}', from: pairing },
  { server: 'pairing', method: 'get', path: '/v1/{id}', from: pairing, response: 'PairPayload' },
  { server: 'pairing', method: 'get', path: '/v1/{id}/status', from: pairing, response: 'PairState' },
  { server: 'pairing', method: 'post', path: '/v1/{id}/result', from: pairing },
  { server: 'party', method: 'ws', path: '/party/v1', from: 'lib/party/relay.ts', body: 'PartyClientMessage', response: 'PartyServerMessage' },
  { server: 'party', method: 'get', path: '/party/v1/parties', from: 'features/party/not-in-party.tsx', response: 'PartyListing' },
  { server: 'jellyfin', method: 'ws', path: '/socket', from: 'features/remote/server-events.ts', query: ['ApiKey', 'deviceId'] },
];

/** Every other file that opens a connection, and why it is not an API call. */
export const FETCHES: Record<string, string> = {
  'lib/community/index.ts': 'listed above',
  'features/party/not-in-party.tsx': 'listed above',
  'lib/pairing/worker.ts': "the relay's own server side",
  'lib/packs.ts': 'downloads a pack from whatever address the user added',
  'lib/css-items/index.ts': 'downloads a style from whatever address the user added',
  'lib/subtitles/embedded/reads.ts': 'reads ranges of the file being played',
  'lib/playback/trickplay.ts': 'downloads an address the server gave',
  'lib/subtitles/libass/native.ts': 'downloads an address the server gave',
  'lib/playback/thumbnails.ts': 'downloads an address the server gave',
  'lib/playback/page-subtitles.ts': 'downloads an address the server gave',
  'lib/playback/subtitle-timing.ts': 'downloads an address the server gave',
  'lib/artwork/worker.ts': 'downloads pictures',
  'lib/artwork/background.ts': 'downloads pictures',
  'lib/cache/images.ts': 'downloads pictures',
  'lib/hosts/shell/tv.ts': 'asks YouTube for a trailer',
  'lib/hosts/tizen/index.ts': 'asks YouTube for a trailer',
  'lib/hosts/webos/service.ts': 'how an LG TV fetches, not what',
  'lib/sports/data.ts': "asks ESPN itself when the server isn't Werk's",
  'lib/jellyfin/servers.ts': "asks a server's public address who it is",
  'lib/jellyfin/connection.ts': 'checks the server answers',
  'lib/jellyfin/config-session.ts': 'the browser build only, same origin as the settings site',
  'lib/usage-stats.ts': 'usage counts, sent only by the hosted web app',
  'lib/licenses.ts': "reads the web build's own file",
  'features/playback-check/use-playback-check.ts': 'the speed test address, listed from `client.url`',
};

/** Client calls that are not to the media server. */
export const NOT_SERVER: string[] = [];
