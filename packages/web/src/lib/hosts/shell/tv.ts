import type { Host } from '..';
import { youTubeResolver } from '@/lib/hosts/youtube';
import { appBridge, ask } from './bridge';
import { leaveOnSecondBack } from './leave';
import { tvAppEngine } from './tv-player';

/** Named as the TVs' web hosts are, which custom CSS matches. */
function tvApp(name: 'tizen' | 'webos', system: string): Host {
  return {
    name,
    tv: true,
    device: () => ({ id: appBridge()?.deviceId, name: appBridge()?.device }),
    system: () => ({
      name: system,
      version: appBridge()?.systemVersion ?? '',
      model: appBridge()?.device ?? '',
    }),
    player: tvAppEngine,
    playerFeatures: ['audio', 'anyFormat'],
    // The renderer's requests aren't held to CORS.
    resolveYouTube: youTubeResolver((url, init) => fetch(url, init), {
      codecs: ['avc1', 'mp4a'],
      // Tizen's player starts a master at its lowest variant; LG's is only known to play one.
      onlyBest: true,
    }),
    back: leaveOnSecondBack,
    exit: () => appBridge()?.send({ type: 'exit' }),
    get findServers() {
      return appBridge()?.findsServers
        ? () =>
            ask({ type: 'find-servers' }, 'servers-found', {
              timeoutMs: 10_000,
            }).then((m) => m.servers)
        : undefined;
    },
  };
}

// eslint-disable-next-line lingui/no-unlocalized-strings -- the system's name
export const tizenAppHost = tvApp('tizen', 'Tizen');
// eslint-disable-next-line lingui/no-unlocalized-strings -- the system's name
export const webosAppHost = tvApp('webos', 'webOS');
