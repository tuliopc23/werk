import { Router, type Request, type Response } from 'express';
import {
  cachedFetcher,
  competition,
  DEFAULT_COMPETITIONS,
  COMPETITIONS,
  listChannels,
  matchChannels,
  programmesFor,
  buildChannelItem,
  searchChannels,
  sporty,
  sportsService,
  type MinQuality,
} from '@aiostreams/core';
import { jf, param, qb, qi, qlist, qs } from './context.js';

/* Fixtures, tables and the channels showing a match; ESPN is asked once for everyone. */
const router: Router = Router({ mergeParams: true });

const service = sportsService(
  cachedFetcher(async (url) => {
    const res = await fetch(url, { signal: AbortSignal.timeout(8000) });
    if (!res.ok) throw new Error(`ESPN answered ${res.status}`);
    return res.json();
  })
);

const DATE = /^\d{4}-\d{2}-\d{2}$/;
const keyOf = (req: Request) =>
  `${param(req, 'sport')}/${param(req, 'league')}`;

/** An unreachable or unknown source answers as a gateway error, not a crash. */
function answer(res: Response, work: Promise<unknown>): Promise<void> {
  return work.then(
    (value) => {
      if (value === null) res.status(404).json({ Message: 'Match not found' });
      else res.json(value);
    },
    () => {
      res.status(502).json({ Message: 'Sports data is unavailable' });
    }
  );
}

const QUALITIES: readonly MinQuality[] = ['4K', 'FHD', 'HD', 'ANY'];

/** An unknown value would compare as no rank at all, so it counts as none asked. */
const minQuality = (asked: string | undefined): MinQuality =>
  QUALITIES.find((q) => q === asked) ?? 'ANY';

router.get(
  '/Werk/Sports/Catalog',
  jf((_req, res) => {
    res.json({ competitions: COMPETITIONS, defaults: DEFAULT_COMPETITIONS });
  })
);

router.get(
  '/Werk/Sports/Hub',
  jf((req, res) => {
    const date = qs(req, 'date') ?? '';
    const leagues = qlist(req, 'leagues').slice(0, 30);
    return answer(
      res,
      service.hub(
        leagues.length ? leagues : [...DEFAULT_COMPETITIONS],
        DATE.test(date) ? date : new Date().toISOString().slice(0, 10),
        qi(req, 'tz', 0)
      )
    );
  })
);

router.get(
  '/Werk/Sports/Competitions/:sport/:league/Matches',
  jf((req, res) => {
    const month = qs(req, 'month') ?? '';
    return answer(
      res,
      service.matches(
        keyOf(req),
        /^\d{4}-\d{2}$/.test(month)
          ? month
          : new Date().toISOString().slice(0, 7)
      )
    );
  })
);

router.get(
  '/Werk/Sports/Competitions/:sport/:league/Standings',
  jf((req, res) => answer(res, service.standings(keyOf(req))))
);

router.get(
  '/Werk/Sports/Competitions/:sport/:league/Teams',
  jf((req, res) => answer(res, service.teams(keyOf(req))))
);

router.get(
  '/Werk/Sports/Teams/:sport/:league/:teamId',
  jf((req, res) => answer(res, service.team(keyOf(req), param(req, 'teamId'))))
);

router.get(
  '/Werk/Sports/Matches/:sport/:league/:eventId',
  jf((req, res) =>
    answer(
      res,
      service.match(keyOf(req), param(req, 'eventId'), qs(req, 'date'))
    )
  )
);

router.get(
  '/Werk/Sports/Matches/:sport/:league/:eventId/Streams',
  jf(async (req, res, ctx) => {
    const key = keyOf(req);
    const match = await service
      .match(key, param(req, 'eventId'), qs(req, 'date'))
      .catch(() => null);
    if (!match) {
      res.status(404).json({ Message: 'Match not found' });
      return;
    }
    const engine = await ctx.engine();
    const scope = ctx.scope();
    const { channels } = await listChannels(engine, scope, {
      startIndex: 0,
      limit: 5000,
    });
    const listed = channels.map(({ meta, number }) => {
      const item = buildChannelItem(ctx.build, meta, { number });
      return {
        meta,
        channel: {
          id: String(item.Id),
          name: String(item.Name ?? ''),
          group: (meta.genres ?? []).join(' '),
        },
      };
    });
    const read = listed.filter((entry) => sporty(entry.channel)).slice(0, 600);
    const kickoff = Date.parse(match.fixture.start);
    const guide = await programmesFor(
      engine,
      scope,
      read.map((entry) => entry.meta),
      kickoff - 30 * 60_000,
      kickoff + 180 * 60_000
    );
    const searched = new Set<string>();
    if (match.fixture.home) {
      const found = await searchChannels(
        engine,
        scope,
        match.fixture.home.shortName,
        20
      ).catch(() => []);
      for (const { meta } of found)
        searched.add(String(buildChannelItem(ctx.build, meta).Id));
    }
    res.json(
      matchChannels(
        match.fixture,
        competition(key)?.name ?? '',
        listed.map((entry) => entry.channel),
        read.flatMap((entry) =>
          (
            guide.get(`${entry.meta.type}|${entry.meta.id}`)?.programmes ?? []
          ).map((p) => ({
            channelId: entry.channel.id,
            title: p.title,
            start: p.start,
            end: p.end,
          }))
        ),
        searched,
        {
          languages: qlist(req, 'lang'),
          regions: qlist(req, 'region'),
          useBroadcasters: qb(req, 'useBroadcasters') !== false,
          minQuality: minQuality(qs(req, 'minQuality')),
        }
      )
    );
  })
);

export default router;
