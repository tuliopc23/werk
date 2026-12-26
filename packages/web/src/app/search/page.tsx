import { createWerkIcon } from '@aiostreams/ui/icons';
import { WerkMark } from '@aiostreams/ui/shared/werk-mark';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import React from 'react';
import { toast } from 'sonner';
import { Button, IconButton } from '@aiostreams/ui/button';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from '@aiostreams/ui/context-menu';
import { TextInput } from '@aiostreams/ui/text-input';
import { cn } from '@aiostreams/ui/core/styling';
import { useDebounce } from '@aiostreams/ui/hooks/debounce';
import { currentHost, type Hearing } from '@/lib/hosts';
import { useAction } from '@/lib/input';
import { useSession } from '@/lib/jellyfin/session';
import { useServerInfo } from '@/lib/jellyfin/server-info';
import type { JellyfinClient } from '@/lib/jellyfin/client';
import { useSearch, useSearchSuggestions } from '@/lib/jellyfin/queries';
import {
  useLiveTvShown,
  useNow,
  useSchedules,
} from '@/features/live-tv/live-tv';
import { settings, useSetting } from '@/lib/settings';
import { linkProblem, parseLink, type PlayLink } from '@/lib/playback/links';
import { useSearchHistory } from './search-history';
import {
  didYouMeanCandidates,
  rankExactFirst,
  relaxedPrefix,
} from './search-rank';
import { cardImages, cardShape, animatedPosterOf } from '@/lib/artwork/urls';
import { itemSubtitle, progressOf } from '@/lib/format';
import { useSpoilers } from '@/lib/spoilers';
import { href, itemPath, navigate, to } from '@/lib/paths';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { PageBody } from '@/components/shell/page';
import { MixedGrid } from '@/components/media/mixed-grid';
import { CardPreviewHost } from '@/components/media/card-preview';
import { ChannelCard } from '@/features/live-tv/channel-card';
import { BATCH } from '@/features/live-tv/channel-list';
import { MediaRow } from '@/components/media/media-row';
import { PosterCard } from '@/components/media/cards';
import { ItemMenu } from '@/components/media/item-menu';
import { PeopleRow } from '@/components/media/people';
import { PillTabs } from '@/components/pill-tabs';
import { FilterBar } from '@/components/filter-bar';
import { EmptyState } from '@/components/empty-state';

const BiCog = createWerkIcon('settings');
const BiHistory = createWerkIcon('history');
const BiMicrophone = createWerkIcon('mic');
const BiPlayCircle = createWerkIcon('play_circle');
const BiSearch = createWerkIcon('search');
const BiX = createWerkIcon('close');

const SUGGESTIONS = 5;
const SEARCH_AFTER_MS = 350;

function nameWords(text: string): string[] {
  return (
    text
      .normalize('NFD')
      .replace(/\p{M}/gu, '')
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu) ?? []
  );
}

/** What the filter bar narrows the results to. */
type SearchKind =
  | 'all'
  | 'movies'
  | 'shows'
  | 'collections'
  | 'episodes'
  | 'people'
  | 'channels';
type FoundKind = Exclude<SearchKind, 'all'>;
const KIND_ORDER: FoundKind[] = [
  'movies',
  'shows',
  'collections',
  'episodes',
  'people',
  'channels',
];

export function SearchPage({ initialTerm }: { initialTerm: string }) {
  const { client, user } = useSession();
  const [kind, setKind] = React.useState<SearchKind>('all');
  const [term, setTerm] = React.useState(initialTerm);
  // A term picked rather than typed, which suggests nothing.
  const [chosen, setChosen] = React.useState(initialTerm);
  const [searched, setSearched] = React.useState(initialTerm);
  const typed = term.trim();
  React.useEffect(() => {
    const timer = setTimeout(() => setSearched(typed), SEARCH_AFTER_MS);
    return () => clearTimeout(timer);
  }, [typed]);
  // A link plays rather than searches, and isn't kept as a recent search.
  const link = React.useMemo(() => parseLink(typed), [typed]);
  const query = link || !typed ? '' : searched;
  const [combine] = useSetting(settings.interface.combineSearch);
  // One search per kind, so neither fills the other's result limit.
  const mixed = useSearch(query, 'Movie,Series', combine);
  const movies = useSearch(query, 'Movie', !combine);
  const shows = useSearch(query, 'Series', !combine);
  const people = useSearch(query, 'Person');
  const live = useLiveTvShown();
  const channels = useSearch(query, 'TvChannel', live);
  // A server's own library also finds these, where catalogs list none.
  const { stock } = useServerInfo();
  const collections = useSearch(query, 'BoxSet', stock);
  const episodes = useSearch(query, 'Episode', stock);
  const collectionItems = collections.isPlaceholderData
    ? []
    : (collections.data?.Items ?? []);
  const episodeItems = episodes.isPlaceholderData
    ? []
    : (episodes.data?.Items ?? []);
  const suggesting = typed !== chosen && !link;
  const suggestions = useSearchSuggestions(
    useDebounce(typed, 200),
    SUGGESTIONS,
    suggesting
  );
  const history = useSearchHistory(user.Id!);
  const choose = (picked: string) => {
    const next = picked.trim();
    setTerm(next);
    setChosen(next);
    setSearched(next);
    history.add(next);
  };
  const voice = useVoice(choose, setTerm);
  // A remote reaches the microphone in one press, and the keyboard only on Select.
  const voiceFirst = !!voice && !!currentHost().tv;

  // Keeps the term in the address, so back returns to the same results.
  React.useEffect(() => {
    if (query !== initialTerm) {
      navigate(to.search(query), { replace: true });
    }
  }, [query, initialTerm]);

  const [activeHint, setActiveHint] = React.useState(-1);
  const hints =
    suggesting && typed.length >= 2
      ? rankExactFirst(
          suggestions.data?.SearchHints ?? [],
          typed,
          (h) => h.Name ?? ''
        )
      : [];
  React.useEffect(() => setActiveHint(-1), [typed, hints.length]);
  useKeyboardCompletions(hints.map((h) => h.Name ?? '').filter(Boolean));
  const searching = query.length >= 2;
  // The kinds answer at different speeds, so a row never shows the last term.
  const movieItems = movies.isPlaceholderData
    ? []
    : rankExactFirst(movies.data?.Items ?? [], query, (i) => i.Name ?? '');
  const showItems = shows.isPlaceholderData
    ? []
    : rankExactFirst(shows.data?.Items ?? [], query, (i) => i.Name ?? '');
  const moviesLoading = movies.isLoading || movies.isPlaceholderData;
  const showsLoading = shows.isLoading || shows.isPlaceholderData;
  // Only people the term names; a search also matches aliases and near spellings.
  const queryWords = nameWords(query);
  const named = (people.isPlaceholderData ? [] : (people.data?.Items ?? []))
    .map((person) => ({ person, words: nameWords(person.Name ?? '') }))
    .filter(({ words }) =>
      queryWords.every((q) => words.some((w) => w.startsWith(q)))
    );
  const peopleFirst = named.some(
    ({ words }) => words.join(' ') === queryWords.join(' ')
  );
  const peopleRow = (
    <PeopleRow
      id="search:people"
      title={t`People`}
      people={named.map(({ person }) => ({
        person: {
          Id: person.Id,
          Name: person.Name,
          PrimaryImageTag: person.ImageTags?.Primary,
        },
      }))}
    />
  );
  const channelItems = channels.isPlaceholderData
    ? []
    : rankExactFirst(channels.data?.Items ?? [], query, (i) => i.Name ?? '');
  const loading =
    (combine ? mixed.isLoading : moviesLoading || showsLoading) ||
    people.isLoading ||
    people.isPlaceholderData;
  const found =
    (combine
      ? !!mixed.data?.Items?.length || !!named.length
      : !!movieItems.length || !!showItems.length || !!named.length) ||
    !!channelItems.length ||
    !!collectionItems.length ||
    !!episodeItems.length;
  // Relaxed server hint lookup for "Did you mean" only when a search finds nothing.
  const relaxed = searching && !loading && !found ? relaxedPrefix(query) : '';
  const fallbackHints = useSearchSuggestions(relaxed, 8, !!relaxed);
  const didYouMean = React.useMemo(() => {
    if (!searching || loading || found) return [];
    const pool = [
      ...(fallbackHints.data?.SearchHints ?? []).map((h) => h.Name ?? ''),
      ...(suggestions.data?.SearchHints ?? []).map((h) => h.Name ?? ''),
      ...history.terms,
    ];
    return didYouMeanCandidates(query, pool, 4);
  }, [
    searching,
    loading,
    found,
    fallbackHints.data?.SearchHints,
    suggestions.data?.SearchHints,
    history.terms,
    query,
  ]);
  // A search that failed outright, as opposed to one that found nothing.
  const failed =
    (combine ? mixed.isError : movies.isError && shows.isError) &&
    people.isError;
  const retry = () => {
    for (const q of [
      mixed,
      movies,
      shows,
      people,
      channels,
      collections,
      episodes,
    ])
      if (q.isError) void q.refetch();
  };

  // Only kinds this search found are offered; a kind the next search lacks
  // falls back to everything rather than to an empty page.
  const mixedItems = mixed.isPlaceholderData
    ? []
    : rankExactFirst(mixed.data?.Items ?? [], query, (i) => i.Name ?? '');
  const kindItems: Partial<Record<FoundKind, BaseItemDto[]>> = {
    movies: combine ? mixedItems.filter((i) => i.Type === 'Movie') : movieItems,
    shows: combine ? mixedItems.filter((i) => i.Type === 'Series') : showItems,
    collections: collectionItems,
    episodes: episodeItems,
  };
  const counts: Record<FoundKind, number> = {
    movies: kindItems.movies!.length,
    shows: kindItems.shows!.length,
    collections: collectionItems.length,
    episodes: episodeItems.length,
    people: named.length,
    channels: live ? channelItems.length : 0,
  };
  const kinds = KIND_ORDER.filter((k) => counts[k] > 0);
  const shownKind: SearchKind =
    kind !== 'all' && kinds.includes(kind) ? kind : 'all';
  const kindShown = (k: FoundKind) => shownKind === 'all' || shownKind === k;
  const kindLabels: Record<SearchKind, string> = {
    all: t`All`,
    movies: t`Movies`,
    shows: t`Shows`,
    collections: t`Collections`,
    episodes: t`Episodes`,
    people: t`People`,
    channels: t`Channels`,
  };
  const narrowed = kindItems[shownKind as FoundKind];

  return (
    <PageBody>
      <h1 data-ui="page-title" className="text-3xl font-bold">
        <Trans>Search</Trans>
      </h1>
      <div className="flex max-w-xl items-center gap-2">
        {voiceFirst && voice.button}
        <TextInput
          autoFocus={!voiceFirst}
          type="search"
          autoComplete="off"
          enterKeyHint="search"
          role="combobox"
          aria-expanded={hints.length > 0}
          aria-controls="search-suggestions-list"
          aria-activedescendant={
            activeHint >= 0 && hints[activeHint]
              ? `search-hint-${activeHint}`
              : undefined
          }
          value={term}
          onValueChange={setTerm}
          onKeyDown={(e) => {
            if (hints.length > 0) {
              if (e.key === 'ArrowDown') {
                e.preventDefault();
                setActiveHint((i) => (i + 1) % hints.length);
                return;
              }
              if (e.key === 'ArrowUp') {
                e.preventDefault();
                setActiveHint((i) => (i <= 0 ? hints.length - 1 : i - 1));
                return;
              }
              if (e.key === 'Escape') {
                setActiveHint(-1);
                return;
              }
            }
            if (e.key !== 'Enter') return;
            if (activeHint >= 0 && hints[activeHint]?.Name) {
              e.preventDefault();
              choose(hints[activeHint].Name!);
              return;
            }
            if (!link) choose(term);
            else if (!linkProblem(link)) navigate(to.link(typed));
          }}
          placeholder={
            voice?.hearing ? t`Listening…` : t`Movies, shows, people or a link`
          }
          leftIcon={<BiSearch className="text-xl" />}
          data-ui="search-input"
          fieldClass="flex-1"
        />
        {!voiceFirst && voice?.button}
      </div>
      {link && <LinkRow link={link} text={typed} />}
      {hints.length > 0 && (
        <ul
          id="search-suggestions-list"
          data-ui="search-suggestions"
          role="listbox"
          className="werk-m3e-group max-w-xl"
        >
          {hints.map((hint, idx) => (
            <li
              key={hint.Id}
              id={`search-hint-${idx}`}
              role="option"
              aria-selected={idx === activeHint}
              data-ui="search-suggestion"
              className={cn(
                'werk-m3e-group-item flex transition-colors',
                idx === activeHint
                  ? 'bg-[var(--mtrl-sys-color-surface-container-highest)]'
                  : 'hover:bg-[var(--mtrl-sys-color-surface-container-high)]'
              )}
            >
              <TermButton
                icon={<BiSearch />}
                label={hint.Name ?? ''}
                detail={[
                  hint.Type === 'Series'
                    ? t`Show`
                    : hint.Type === 'Movie'
                      ? t`Movie`
                      : hint.Type === 'Person'
                        ? t`Person`
                        : undefined,
                  hint.ProductionYear?.toString(),
                ]
                  .filter(Boolean)
                  .join(' · ')}
                onClick={() => choose(hint.Name ?? '')}
              />
            </li>
          ))}
        </ul>
      )}
      {!typed && history.terms.length > 0 && (
        <section data-ui="search-history" className="max-w-xl space-y-1">
          <div className="flex items-center justify-between gap-3">
            <h2
              data-ui="section-title"
              className="text-sm font-semibold text-[--muted]"
            >
              <Trans>Recent searches</Trans>
            </h2>
            <Button size="sm" intent="gray-link" onClick={history.clear}>
              <Trans>Clear all</Trans>
            </Button>
          </div>
          <ul className="-mx-2">
            {history.terms.map((term) => (
              <li
                key={term}
                data-ui="search-history-item"
                className="flex items-center rounded-lg transition-colors hover:bg-[var(--mtrl-sys-color-surface-container-high)]"
              >
                {/* A TV, with no remove button, holds Select for it. */}
                <ContextMenu>
                  <ContextMenuTrigger asChild>
                    <TermButton
                      icon={<BiHistory />}
                      label={term}
                      onClick={() => choose(term)}
                    />
                  </ContextMenuTrigger>
                  <ContextMenuContent data-ui="search-history-menu">
                    <ContextMenuItem onClick={() => history.remove(term)}>
                      <BiX />
                      <Trans>Remove</Trans>
                    </ContextMenuItem>
                  </ContextMenuContent>
                </ContextMenu>
                {!currentHost().tv && (
                  <IconButton
                    size="sm"
                    intent="gray-basic"
                    className="me-1 flex-none rounded-full"
                    icon={<BiX className="text-lg" />}
                    aria-label={t`Remove ${term}`}
                    onClick={() => history.remove(term)}
                  />
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
      {searching && kinds.length > 1 && (
        <FilterBar name="search">
          <PillTabs
            name="search-kind"
            options={(['all', ...kinds] as SearchKind[]).map((value) => ({
              value,
              label: kindLabels[value],
              note: value === 'all' ? undefined : String(counts[value]),
            }))}
            value={shownKind}
            onChange={setKind}
          />
        </FilterBar>
      )}
      {searching && (
        <div
          data-ui="search-results"
          className="space-y-8"
          onClickCapture={(e) => {
            if ((e.target as HTMLElement).closest('a')) history.add(query);
          }}
        >
          <CardPreviewHost>
            {narrowed ? (
              // One kind reads as a grid, not as a row to scroll.
              <MixedGrid items={narrowed} client={client} />
            ) : (
              <>
                {peopleFirst && kindShown('people') && peopleRow}
                {shownKind === 'all' &&
                  (combine ? (
                    <MixedGrid
                      items={mixedItems}
                      client={client}
                      loading={mixed.isLoading}
                    />
                  ) : (
                    <>
                      <ResultRow
                        id="search:movies"
                        title={t`Movies`}
                        items={movieItems}
                        loading={moviesLoading}
                        client={client}
                      />
                      <ResultRow
                        id="search:shows"
                        title={t`Shows`}
                        items={showItems}
                        loading={showsLoading}
                        client={client}
                      />
                    </>
                  ))}
                {shownKind === 'all' && !!collectionItems.length && (
                  <ResultRow
                    id="search:collections"
                    title={t`Collections`}
                    items={collectionItems}
                    loading={false}
                    client={client}
                  />
                )}
                {shownKind === 'all' && !!episodeItems.length && (
                  <ResultRow
                    id="search:episodes"
                    title={t`Episodes`}
                    items={episodeItems}
                    loading={false}
                    client={client}
                  />
                )}
                {!peopleFirst && kindShown('people') && peopleRow}
                {live && kindShown('channels') && (
                  <ChannelRow
                    items={channelItems}
                    loading={channels.isLoading || channels.isPlaceholderData}
                  />
                )}
              </>
            )}
          </CardPreviewHost>
        </div>
      )}
      {searching && !loading && !found && failed && (
        <EmptyState
          variant="aperture"
          meta={<Trans>00 / SEARCH</Trans>}
          title={<Trans>Search didn’t answer</Trans>}
          retry={retry}
        >
          <Trans>The server couldn’t be reached. Try again in a moment.</Trans>
        </EmptyState>
      )}
      {searching && !loading && !found && !failed && (
        <EmptyState
          variant="aperture"
          meta={<Trans>0 RESULTS · STANDBY</Trans>}
          title={<Trans>Nothing found for “{query}”</Trans>}
          action={{
            label: <Trans>Browse Discover</Trans>,
            onClick: () => navigate(to.discover()),
          }}
        >
          {didYouMean.length > 0 ? (
            <div className="mt-2 flex flex-wrap items-center justify-center gap-2">
              <span className="text-sm text-[var(--mtrl-sys-color-on-surface-variant)]">
                <Trans>Did you mean:</Trans>
              </span>
              {didYouMean.map((suggestion) => (
                <button
                  key={suggestion}
                  type="button"
                  onClick={() => choose(suggestion)}
                  className="rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-high)] px-3.5 py-1.5 text-sm font-semibold text-[var(--mtrl-sys-color-on-surface)] transition-colors hover:border-[var(--mtrl-sys-color-primary)] hover:text-[var(--mtrl-sys-color-primary)]"
                >
                  {suggestion}
                </button>
              ))}
            </div>
          ) : !fallbackHints.isLoading ? (
            <Trans>Try another spelling, or fewer words.</Trans>
          ) : null}
        </EmptyState>
      )}
      {!searching && (
        // Before anything is typed, the page rests on the mark rather than a blank ground.
        <div data-ui="empty-state" data-idle aria-hidden>
          <WerkMark className="size-28" />
        </div>
      )}
    </PageBody>
  );
}

function ChannelRow({
  items,
  loading,
}: {
  items: BaseItemDto[];
  loading: boolean;
}) {
  const schedules = useSchedules([items.slice(0, BATCH).map((c) => c.Id!)]);
  const now = useNow();
  return (
    <MediaRow
      id="search:channels"
      title={t`Channels`}
      shape="wide"
      loading={loading}
    >
      {items.map((channel) => (
        <ChannelCard
          key={channel.Id}
          channel={channel}
          programmes={schedules.get(channel.Id!)}
          now={now}
        />
      ))}
    </MediaRow>
  );
}

/** Plays the link, or says why this device can't, opening the settings where one would let it. */
function LinkRow({ link, text }: { link: PlayLink; text: string }) {
  const problem = linkProblem(link);
  const fix = problem?.inSettings;
  const Icon = fix ? BiCog : BiPlayCircle;
  return (
    <div data-ui="search-link" className="-mx-2 flex max-w-xl">
      <button
        type="button"
        data-focus="own"
        disabled={!!problem && !fix}
        className="flex min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-2 text-start transition-colors focus-visible:bg-white/10 enabled:hover:bg-white/[0.04] disabled:opacity-60 [[data-tv]_&]:py-3"
        onClick={() => navigate(fix ? to.settings('player') : to.link(text))}
      >
        <Icon className="flex-none text-2xl text-[--muted]" />
        <span className="min-w-0 flex-1">
          <span className="block truncate">
            {link.kind === 'file' ? (
              <Trans>Play file</Trans>
            ) : (
              <Trans>Play link</Trans>
            )}
          </span>
          <span
            className={cn(
              'block text-sm text-[--muted]',
              !problem && 'truncate'
            )}
          >
            {problem?.reason ?? link.name}
          </span>
        </span>
      </button>
    </div>
  );
}

/** Offers the suggestions on the on-screen keyboard too, where a remote can reach them while typing. */
function useKeyboardCompletions(names: string[]) {
  const show = currentHost().keyboardCompletions;
  const key = names.join('\n');
  React.useEffect(() => {
    show?.(key ? key.split('\n') : []);
  }, [show, key]);
  React.useEffect(() => () => show?.([]), [show]);
}

const TermButton = React.forwardRef<
  HTMLButtonElement,
  React.ButtonHTMLAttributes<HTMLButtonElement> & {
    icon: React.ReactElement<{ className?: string }>;
    label: string;
    detail?: string;
  }
>(function TermButton({ icon, label, detail, className, ...props }, ref) {
  return (
    <button
      ref={ref}
      type="button"
      data-focus="own"
      className={cn(
        'flex min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-2 text-start focus-visible:bg-white/10 [[data-tv]_&]:py-3',
        className
      )}
      {...props}
    >
      {React.cloneElement(icon, {
        className: 'flex-none text-lg text-[--muted]',
      })}
      <span className="truncate">{label}</span>
      {detail && (
        <span className="flex-none text-sm text-[--muted]">{detail}</span>
      )}
    </button>
  );
});

function ResultRow({
  id,
  title,
  items,
  loading,
  client,
}: {
  id: string;
  title: string;
  items: BaseItemDto[];
  loading: boolean;
  client: JellyfinClient;
}) {
  const { hidesLength } = useSpoilers();
  const landscape =
    items.length > 0 &&
    items.filter((i) => cardShape(i) === 'landscape').length > items.length / 2;
  return (
    <MediaRow
      id={id}
      title={title}
      shape={landscape ? 'wide' : 'poster'}
      loading={loading}
    >
      {items.map((item) => (
        <ItemMenu key={item.Id} item={item}>
          <PosterCard
            href={href(itemPath(item))}
            shape={landscape ? 'landscape' : 'poster'}
            image={(width) =>
              cardImages(client, item, landscape ? 'landscape' : 'poster', {
                maxWidth: width,
              })
            }
            animated={animatedPosterOf(item)}
            title={item.Name ?? ''}
            subtitle={itemSubtitle(item)}
            itemType={item.Type}
            watched={item.UserData?.Played}
            favourite={item.UserData?.IsFavorite}
            unwatched={item.UserData?.UnplayedItemCount ?? undefined}
            progress={hidesLength(item) ? null : progressOf(item)}
          />
        </ItemMenu>
      ))}
    </MediaRow>
  );
}

function useVoice(
  onHeard: (heard: string) => void,
  onWords: (words: string) => void
) {
  const listen = currentHost().listen;
  const [hearing, setHearing] = React.useState<Hearing | null>(null);
  const listening = React.useRef<AbortController | null>(null);
  React.useEffect(() => () => listening.current?.abort(), []);
  useAction(
    'back',
    () => {
      listening.current?.abort();
    },
    !!hearing
  );
  if (!listen) return null;
  const toggle = () => {
    if (listening.current) return listening.current.abort();
    const current = new AbortController();
    listening.current = current;
    setHearing({ level: 0, text: null });
    listen({
      hearing: (heard) => {
        setHearing(heard);
        if (heard.text) onWords(heard.text);
      },
      signal: current.signal,
    })
      .then((heard) => heard && onHeard(heard))
      .catch((e: Error) => toast(e.message))
      .finally(() => {
        listening.current = null;
        setHearing(null);
      });
  };
  const button = (
    <div className="relative flex-none">
      {hearing && (
        <span
          aria-hidden
          className="absolute inset-0 rounded-full bg-brand-500/40 transition-transform duration-100"
          style={{ transform: `scale(${1 + hearing.level * 0.6})` }}
        />
      )}
      <IconButton
        data-ui="search-voice"
        data-listening={!!hearing || undefined}
        autoFocus={!!currentHost().tv}
        intent={hearing ? 'primary' : 'gray-subtle'}
        className="relative rounded-full"
        icon={<BiMicrophone className="text-xl" />}
        aria-label={hearing ? t`Stop listening` : t`Search by voice`}
        aria-pressed={!!hearing}
        onClick={toggle}
      />
    </div>
  );
  return { hearing, button };
}
