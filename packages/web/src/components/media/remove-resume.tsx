import { t } from '@lingui/core/macro';
import { useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { focusOn, keyboardFocus } from '@/lib/input';
import { itemTitle } from '@/lib/format';
import { useKey } from '@/lib/jellyfin/queries';
import { takeOut } from '@/lib/jellyfin/resume-list';
import { useClearResume, useRestoreResume } from '@/lib/jellyfin/watch-state';
import type { BaseItemDto, BaseItemDtoQueryResult } from '@/lib/jellyfin/types';

/** Long enough to read the toast and reach Undo with a remote. */
const UNDO_MS = 8000;

/**
 * Takes a title off Continue watching, with a toast whose Undo puts it back
 * where it stood in the row, at the point it was stopped.
 */
export function useRemoveFromResume() {
  const queryClient = useQueryClient();
  const key = useKey();
  const clear = useClearResume();
  const restore = useRestoreResume();
  return (item: BaseItemDto) => {
    // Where it stands now, read before the removal takes it out.
    const { taken } = takeOut(
      queryClient.getQueryData<BaseItemDtoQueryResult>([...key, 'resume']),
      item.Id!
    );
    const removal = clear.mutateAsync(item);
    // Arrows can't reach a toast, so a removal made from keys focuses Undo.
    const byKeys = !!keyboardFocus();
    let undone = false;
    const undo = async () => {
      if (undone) return;
      undone = true;
      // The position goes back only once it was cleared, never before.
      const cleared = await removal.then(
        () => true,
        () => false
      );
      // A removal the server refused left the title where it was.
      if (!cleared) return;
      try {
        await restore.mutateAsync({ item, taken });
      } catch {
        toast.error(t`It couldn't be put back on Continue watching`);
      }
    };
    const title = itemTitle(item);
    const id = toast(t`Removed ${title} from Continue watching`, {
      duration: UNDO_MS,
      // sonner styles its buttons by data-button.
      action: (
        <button
          type="button"
          data-button
          data-action
          data-ui="undo-remove-resume"
          ref={(el) => {
            if (el && byKeys) focusOn(el);
          }}
          onClick={() => {
            toast.dismiss(id);
            void undo();
          }}
        >
          {t`Undo`}
        </button>
      ),
    });
    void removal.catch(() => {
      toast.dismiss(id);
      toast.error(t`It couldn't be removed from Continue watching`);
    });
  };
}
