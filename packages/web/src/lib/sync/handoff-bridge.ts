/**
 * Connects `UserHandoffHub` WSS when a Werk Account session is active,
 * feeding inbound commands straight into the existing `sendRemote(...)` dispatcher
 * so all cold-start buffering (`useRemoteHandler`) works identically.
 */
import { sendRemote, type RemoteCommand } from '@/lib/remote/commands';
import {
  fetchHandoffTicket,
  getWerkSyncSession,
  type HandoffCommand,
} from './client';

export function mapHandoffCommand(command: HandoffCommand): RemoteCommand | null {
  switch (command._tag) {
    case 'PlayNow':
      return {
        kind: 'play',
        itemId: command.media.itemId,
        startMs: command.media.positionMs,
        sourceId: command.media.sourceId,
      };
    case 'QueueNext':
      return {
        kind: 'queue',
        itemIds: [command.media.itemId],
        soon: true,
      };
    case 'RemoteTransport':
      switch (command.action) {
        case 'play':
          return { kind: 'key', key: { action: 'play' } };
        case 'pause':
          return { kind: 'key', key: { action: 'pause' } };
        case 'seek':
          return typeof command.value === 'number'
            ? { kind: 'key', key: { action: 'seek', position: command.value } }
            : null;
        default:
          return null;
      }
    case 'PullHere':
      return null;
  }
}

export interface HandoffConnection {
  sendHeartbeat: (nowPlayingTitle?: string | null) => void;
  close: () => void;
}

export async function connectHandoffHub(
  onCommand: (cmd: HandoffCommand) => void = (cmd) => {
    const mapped = mapHandoffCommand(cmd);
    if (mapped) sendRemote(mapped);
  }
): Promise<HandoffConnection | null> {
  if (!getWerkSyncSession()) return null;

  const { wsUrl } = await fetchHandoffTicket();
  const ws = new WebSocket(wsUrl);

  ws.addEventListener('message', (event) => {
    try {
      const msg = JSON.parse(String(event.data)) as {
        type?: string;
        command?: HandoffCommand;
      };
      if (msg.type === 'command' && msg.command) {
        onCommand(msg.command);
      }
    } catch {
      // Ignore malformed frames
    }
  });

  const sendHeartbeat = (nowPlayingTitle?: string | null) => {
    if (ws.readyState !== WebSocket.OPEN) return;
    const payload =
      nowPlayingTitle === undefined
        ? { type: 'heartbeat' }
        : { type: 'heartbeat', nowPlayingTitle };
    ws.send(JSON.stringify(payload));
  };

  return {
    sendHeartbeat,
    close: () => {
      try {
        // eslint-disable-next-line lingui/no-unlocalized-strings
        ws.close(1000, 'Client disconnect');
      } catch {
        // Ignore close errors
      }
    },
  };
}
