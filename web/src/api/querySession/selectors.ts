/**
 * What a tab and a batch show of their state: their progress, their
 * durations, the stage they are at, the result shown, and whether they can be
 * stopped or refreshed.
 */

import { type QueryResult, type QueryTab, type SessionState } from './state'
import { mostAdvanced, shareOf } from '@/utils/progress'

/**
 * Progress of a query, shown by the dot of its tab.
 *
 * - `idle`: no query yet (tab of an editor before its first batch);
 * - `waiting`: waiting for its turn (limited parallel run);
 * - `executing`: started, no result received;
 * - `loading`: columns received, rows being received;
 * - `done`: complete result;
 * - `stopped`: stopped by the user, the rows received kept;
 * - `error`: failure.
 */
export type TabProgress =
  'idle' | 'waiting' | 'executing' | 'loading' | 'done' | 'stopped' | 'error'

/**
 * Progress of the query of a tab.
 *
 * @param tab Tab of the query.
 */
export function tabProgress(tab: QueryTab): TabProgress {
  if (tab.interrupted) {
    return 'stopped'
  }
  if (tab.error !== null) {
    return 'error'
  }
  if (tab.done) {
    return 'done'
  }
  if (tab.startedAt === null) {
    return 'waiting'
  }
  return tab.result === null ? 'executing' : 'loading'
}

/**
 * Execution time of a query, in milliseconds: the one measured by the server,
 * to the microsecond, once the columns are received; otherwise, since its
 * start (until its end for a query without a result, until `now` while it
 * runs); `null` as long as it waits for its turn.
 *
 * @param tab Tab of the query.
 * @param now Present instant (`performance.now()`).
 */
export function executionDuration(tab: QueryTab, now: number): number | null {
  if (tab.result) {
    return tab.result.executionUs / 1000
  }
  if (tab.startedAt === null) {
    return null
  }
  return (tab.endedAt ?? now) - tab.startedAt
}

/**
 * Transfer and display time of the rows, in milliseconds: from the reception
 * of the columns to the end of the query. It runs until `now` during the
 * reception; `null` without a result.
 *
 * @param tab Tab of the query.
 * @param now Present instant (`performance.now()`).
 */
export function transferDuration(tab: QueryTab, now: number): number | null {
  return tab.columnsAt === null ? null : (tab.endedAt ?? now) - tab.columnsAt
}

/**
 * Completed share of a query, from 0 to 1, for the progress bar of its tab;
 * `null` when it is unknown (indeterminate bar).
 *
 * - waiting: 0;
 * - executing: the share told by its engine, unknown without it;
 * - receiving: the most advanced of the share told by its engine and of the
 *   rows received out of the maximum number of rows announced by the server
 *   (Prisme's limit or the user's); unknown without either. After `resume`,
 *   the rows of an ended query out of those it received;
 * - ended, successfully, stopped or in error: 1.
 *
 * @param tab Tab of the query.
 */
export function tabFraction(tab: QueryTab): number | null {
  switch (tabProgress(tab)) {
    case 'waiting':
      return 0
    case 'done':
    case 'stopped':
    case 'error':
      return 1
    case 'executing':
      return engineShare(tab)
    case 'loading': {
      const rows = tab.result
        ? shareOf(tab.result.rowCount, tab.awaitedRows ?? tab.result.expectedRows)
        : null
      return mostAdvanced(rows, engineShare(tab))
    }
    default:
      return null
  }
}

/**
 * Share of a query told by its engine, `null` when it told none.
 *
 * @param tab Tab of the query.
 */
function engineShare(tab: QueryTab): number | null {
  return tab.engineProgress?.fraction ?? null
}

/**
 * Stage of a running query, as its engine names it ("Copying to tmp
 * table"); `null` once it has ended, or when its engine names none.
 *
 * @param tab Tab of the query.
 */
export function runningStage(tab: QueryTab): string | null {
  const progress = tabProgress(tab)
  return progress === 'executing' || progress === 'loading'
    ? (tab.engineProgress?.stage ?? null)
    : null
}

/**
 * Has the query of a tab failed? A query stopped by the user has not: the rows
 * it received stay a result, which the grid, the Pivoteur and the exports
 * take.
 *
 * @param tab Tab of the query.
 */
export function failed(tab: QueryTab): boolean {
  return tab.error !== null && !tab.interrupted
}

/**
 * Can the query of a tab be stopped? It belongs to the batch running, and has
 * not ended: running, or waiting for its turn. A query taken back ended, whose
 * rows are still arriving (`awaitedRows`), has nothing left to stop.
 *
 * @param state State of the session.
 * @param tab Tab of the query.
 */
export function stoppable(state: SessionState, tab: QueryTab): boolean {
  return (
    !tab.done && tab.awaitedRows === null && tab.batch === state.batch && state.status === 'running'
  )
}

/**
 * Progress of a batch of queries, for the tab of its editor.
 */
export interface BatchProgress {
  /**
   * Stage of the batch, as that of a query: running while one of its queries
   * runs, then ended in error if one failed, stopped if the user stopped
   * one, done otherwise.
   */
  progress: TabProgress
  /**
   * Completed share of the batch, from 0 to 1, `null` when unknown.
   */
  fraction: number | null
}

/**
 * Progress of the last batch of a session, from the tabs of its queries:
 * while one runs, the most advanced stage among those still running
 * (receiving, then executing, then waiting), and the mean of their completed
 * shares, an unknown share counting as nothing; unknown when no share is
 * known. Once all have ended: `error` if one failed, otherwise `stopped` if
 * the user stopped one, `done` otherwise. Without any query in the batch:
 * `executing` with an unknown share while the batch runs (started, its
 * queries not announced yet by the server), so that the tab of the editor
 * keeps its dot from the run on; `null` otherwise.
 *
 * @param state Tabs, status and number of the last batch of the session.
 */
export function batchProgress(
  state: Pick<SessionState, 'tabs' | 'batch' | 'status'>,
): BatchProgress | null {
  const tabs = state.tabs.filter((tab) => tab.batch === state.batch)
  if (tabs.length === 0) {
    return state.status === 'running' ? { progress: 'executing', fraction: null } : null
  }
  const stages = tabs.map(tabProgress)
  const running = (['loading', 'executing', 'waiting'] as const).find((stage) =>
    stages.includes(stage),
  )
  if (running === undefined) {
    const ended = (['error', 'stopped'] as const).find((stage) => stages.includes(stage))
    return { progress: ended ?? 'done', fraction: 1 }
  }
  const known = tabs.map(tabFraction).filter((fraction) => fraction !== null)
  const fraction =
    known.length === 0 ? null : known.reduce((sum, value) => sum + value, 0) / tabs.length
  return { progress: running, fraction }
}

/**
 * Refresh of a tab, for its button:
 *
 * - `running`: the refresh runs, it can be stopped;
 * - `queued`: it waits for the end of the running batch, it can be cancelled;
 * - `idle`: the tab can be refreshed;
 * - `refused`: its query only runs again from the editor (a write, a
 *   setting of the session, a statement that runs others: `refreshRefusal`);
 * - `unavailable`: no refresh (query still running, session opening).
 *
 * A tab of a closed session can be refreshed: the refresh reopens it.
 */
export type RefreshState = 'running' | 'queued' | 'idle' | 'refused' | 'unavailable'

/**
 * Refresh state of a tab.
 *
 * @param state State of the session.
 * @param tab Tab of the query.
 */
export function refreshState(state: SessionState, tab: QueryTab): RefreshState {
  if (tab.previous !== null) {
    return 'running'
  }
  if (state.refreshQueue.includes(tab.id)) {
    return 'queued'
  }
  if (tab.refreshRefusal !== null) {
    return 'refused'
  }
  return state.status !== 'connecting' && tab.done ? 'idle' : 'unavailable'
}

/**
 * Result shown by a tab: that of its query, or, during a refresh, the
 * previous one until the new columns arrive.
 *
 * @param tab Tab of the query.
 */
export function shownResult(tab: QueryTab): QueryResult | null {
  return tab.result ?? tab.previous?.result ?? null
}

/**
 * Does a tab show a grid, that is a result with columns?
 *
 * @param tab Tab of the query.
 */
export function showsGrid(tab: QueryTab): boolean {
  return (shownResult(tab)?.columns.length ?? 0) > 0
}

/**
 * Memory of a cell of a result in the page beside its text, in bytes: the
 * header of its string and its place in the row. The text itself is that of
 * the message received, which its cells keep in memory (`rowsText.ts`).
 */
const CELL_OVERHEAD = 28

/**
 * Memory of a row of a result in the page beside its cells, in bytes.
 */
const ROW_OVERHEAD = 36

/**
 * Memory that the rows of a result take in the page, in bytes, estimated
 * from the volume received (`docs/reference/PERFORMANCES.md`, section 28);
 * 0 without a grid.
 *
 * @param tab Tab of the query.
 */
export function memoryEstimate(tab: QueryTab): number {
  const result = shownResult(tab)
  if (result === null || result.rowCount === 0) {
    return 0
  }
  return tab.bytes + result.rowCount * (ROW_OVERHEAD + result.columns.length * CELL_OVERHEAD)
}

/**
 * Place, in the editor's text, of the error its engine placed in the query
 * of a tab, in UTF-16 units: the character it names, or the last one of the
 * query for an error at its end (`syntax error at end of input`); `null`
 * without a position, or when the text of the query changed in the editor
 * since it ran.
 *
 * @param tab Tab of the query.
 * @param text Text of the editor.
 */
export function errorOffset(tab: QueryTab, text: string): number | null {
  if (tab.errorAt === null || tab.start === null || tab.sql === '') {
    return null
  }
  if (text.slice(tab.start, tab.start + tab.sql.length) !== tab.sql) {
    return null
  }
  const before = Array.from(tab.sql)
    .slice(0, tab.errorAt - 1)
    .join('')
  return tab.start + Math.min(before.length, tab.sql.length - 1)
}
