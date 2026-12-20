import { cn } from '@aiostreams/ui/core/styling';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { settings, useSetting } from '@/lib/settings';

/** A card's place while it loads: its picture's shape and its caption's lines. */
export function CardSkeleton({
  ratio,
  still,
}: {
  ratio: 'poster' | 'wide';
  /** Not fetching yet, so it holds still. */
  still?: boolean;
}) {
  const [lines] = useSetting(settings.interface.posterLines);
  const caption = ratio === 'wide' ? 2 : lines.length;
  const bar = cn('rounded-full', still && 'animate-none');
  return (
    <div data-ui="card-skeleton" aria-hidden>
      <Skeleton
        data-card-frame
        data-ratio={ratio}
        className={cn('h-auto w-full', still && 'animate-none')}
      />
      {caption > 0 && (
        <div data-card-caption className="space-y-1.5">
          <Skeleton className={cn(bar, 'h-3.5 w-4/5')} />
          {caption > 1 && <Skeleton className={cn(bar, 'h-3 w-1/2')} />}
        </div>
      )}
    </div>
  );
}
