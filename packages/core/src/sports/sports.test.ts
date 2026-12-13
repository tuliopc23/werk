import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { cachedFetcher } from './fetcher.js';
import { parseScoreboard, parseStandings } from './espn.js';
import { matchChannels, readChannel, teamTokens } from './matcher.js';
import { competition, DEFAULT_COMPETITIONS } from './catalog.js';

const eng = competition('soccer/eng.1')!;
const board = {
  events: [
    {
      id: '1',
      date: '2026-12-12T15:00Z',
      competitions: [
        {
          date: '2026-12-12T15:00Z',
          status: {
            type: {
              state: 'post',
              name: 'STATUS_FULL_TIME',
              shortDetail: 'FT',
            },
          },
          broadcasts: [{ names: ['Peacock'] }],
          competitors: [
            {
              homeAway: 'home',
              score: '0',
              form: 'LDDLD',
              team: { id: '370', displayName: 'Manchester United' },
            },
            {
              homeAway: 'away',
              score: '2',
              winner: true,
              team: { id: '337', displayName: 'Brentford' },
            },
          ],
          details: [
            {
              scoringPlay: true,
              team: { id: '337' },
              clock: { displayValue: "5'" },
              athletesInvolved: [{ shortName: 'J. Anthony' }],
            },
          ],
        },
      ],
    },
  ],
};

describe('sports', () => {
  const [fixture] = parseScoreboard(eng, board);

  it('reads a fixture', () => {
    assert.equal(fixture.status, 'finished');
    assert.equal(fixture.winner, 'away');
    assert.deepEqual(fixture.goals, [
      { side: 'away', player: 'J. Anthony', minute: "5'", note: undefined },
    ]);
    assert.deepEqual(fixture.home!.form, ['L', 'D', 'D', 'L', 'D']);
  });

  it('reads standings by stat name', () => {
    const groups = parseStandings({
      children: [
        {
          name: 'A',
          standings: {
            entries: [
              {
                team: { id: '1', displayName: 'X' },
                stats: [
                  { name: 'points', value: 31 },
                  { name: 'rank', value: 2 },
                ],
              },
              {
                team: { id: '2', displayName: 'Y' },
                stats: [
                  { name: 'rank', value: 1 },
                  { name: 'points', value: 40 },
                ],
              },
            ],
          },
        },
      ],
    });
    assert.deepEqual(
      groups[0].rows.map((r) => [r.team.name, r.points]),
      [
        ['Y', 40],
        ['X', 31],
      ]
    );
  });

  it('reads a channel name', () => {
    const read = readChannel('BR: SporTV 2 FHD');
    assert.deepEqual(
      [read.clean, read.language, read.quality],
      ['SporTV 2', 'pt', 'FHD']
    );
    assert.ok(teamTokens('Manchester United').includes('man utd'));
  });

  it('ranks guide, event and broadcaster feeds', () => {
    const found = matchChannels(
      fixture,
      eng.name,
      [
        { id: 'guide', name: 'UK: Sky Sports Main Event HD' },
        { id: 'ppv', name: 'PPV 04 | Man Utd vs Brentford 4K' },
        { id: 'tv', name: 'BR| ESPN FHD' },
        { id: 'news', name: 'UK: BBC News' },
      ],
      [
        {
          channelId: 'guide',
          title: 'Live: Manchester United v Brentford',
          start: Date.parse('2026-12-12T14:30Z'),
          end: Date.parse('2026-12-12T17:00Z'),
        },
      ],
      new Set(),
      { languages: [], regions: [], useBroadcasters: true, minQuality: 'ANY' }
    );
    assert.deepEqual(
      found.map((s) => [s.channelId, s.source]),
      [
        ['guide', 'guide'],
        ['ppv', 'event'],
        ['tv', 'broadcaster'],
      ]
    );
  });

  it('keeps the last answer when the source fails', async () => {
    let calls = 0;
    const get = cachedFetcher(async () => {
      if (calls++) throw new Error('down');
      return 'ok';
    });
    assert.equal(await get('u', 0), 'ok');
    assert.equal(await get('u', 0), 'ok');
  });

  it('starts with eleven competitions', () =>
    assert.equal(DEFAULT_COMPETITIONS.length, 11));

  it('never runs more than six requests at once', async () => {
    let running = 0;
    let most = 0;
    const get = cachedFetcher(async (url) => {
      most = Math.max(most, ++running);
      await new Promise((done) => setTimeout(done, 1));
      running--;
      return url;
    });
    // Twice over, so a slot that leaked or was never freed would show.
    for (const round of ['a', 'b']) {
      const asked = Array.from({ length: 20 }, (_, i) => `${round}${i}`);
      assert.deepEqual(await Promise.all(asked.map((u) => get(u, 0))), asked);
      assert.equal(most, 6);
    }
  });
});
