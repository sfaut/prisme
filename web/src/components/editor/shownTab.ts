/**
 * Choice of the result tab shown by the view of an editor (`EditorView`), as
 * its tabs change: the first tab of a new batch; the tab saved with the
 * display of the editor, when the saved tabs are read with it; the first
 * remaining tab when the one shown disappears. A tab added to a batch
 * already there, a further result of a statement, leaves the tab shown.
 *
 * A new batch is told by the batch of its tabs, never by their ids: the
 * internal database gives the ids of the tabs it deleted to the next ones
 * (`result_tabs` has no `AUTOINCREMENT`), so a batch can replace its tabs
 * by tabs of the same ids.
 */

/**
 * Tab, as the choice reads it.
 */
export interface ShownTabCandidate {
  /**
   * Id of the tab.
   */
  id: number
  /**
   * Batch of its query.
   */
  batch: number
}

/**
 * Tab to show once the tabs changed.
 *
 * @param tabs Tabs, in order.
 * @param previous Tabs before the change; `undefined` at first.
 * @param shown Id of the tab shown before the change, or saved with the
 *     editor; `0` for none.
 */
export function nextShownTab(
  tabs: readonly ShownTabCandidate[],
  previous: readonly ShownTabCandidate[] | undefined,
  shown: number,
): number {
  const batches = new Set(previous?.map((tab) => tab.batch))
  const fresh = tabs.find((tab) => !batches.has(tab.batch))
  const ids = tabs.map((tab) => tab.id)
  // The saved tabs read with the editor keep the one it showed.
  const restored = previous?.length === 0 && ids.includes(shown)
  if (fresh !== undefined && !restored) {
    return fresh.id
  }
  return ids.includes(shown) ? shown : (ids[0] ?? 0)
}
