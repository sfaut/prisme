/**
 * State of a query session: its tabs, their results and their runs, as the
 * interface shows them, and the empty values they start from.
 */

import type { AttachedDatabase } from '../generated/AttachedDatabase'
import type { ColumnTypeInfo } from '../generated/ColumnTypeInfo'
import type { ExecutionProgress } from '../generated/ExecutionProgress'
import type { GridDisplay } from '../generated/GridDisplay'
import type { LimitReport } from '../generated/LimitReport'
import type { Location as DatabaseLocation } from '../generated/Location'
import type { Namespace } from '../generated/Namespace'
import type { RefreshRefusal } from '../generated/RefreshRefusal'
import type { SelectionRange } from '../generated/SelectionRange'
import type { ServerMessage } from '../generated/ServerMessage'
import type { SourceInfo } from '../generated/SourceInfo'
import type { TransactionState } from '../generated/TransactionState'
import type { StatementOutcome } from '../generated/StatementOutcome'
import type { StatementVerb } from '../generated/StatementVerb'
import type { ResultChart } from '@/api/generated/ResultChart'
import type { TabPivot } from '../generated/TabPivot'
import type { Message } from '@/api/messages'

/**
 * Result cell: text, or `null` for NULL.
 */
export type Cell = string | null

/**
 * Queries of the text to run: the one under the cursor; without a cursor,
 * those touched by the selected passages, or only the selected text; without
 * either, all of them.
 */
export interface RunTarget {
  /**
   * Position of the cursor, in UTF-16 units: only the query found there runs.
   */
  cursor?: number
  /**
   * Passages selected in the text: the queries they touch run, in parallel.
   */
  selection?: SelectionRange[]
  /**
   * With `selection`, runs only the selected text, cut out of the queries it
   * touches; without a selection, nothing runs.
   */
  exact?: boolean
  /**
   * Cell of a notebook whose text it is: all its queries run, one after the
   * other, without a limit added.
   */
  cell?: number
}

/**
 * Stage of the session.
 *
 * - `connecting`: opening the WebSocket and connecting to the target server;
 * - `ready`: ready to run queries;
 * - `running`: a batch of queries is running;
 * - `closed`: WebSocket closed, the session must be reopened.
 */
export type SessionStatus = 'connecting' | 'ready' | 'running' | 'closed'

/**
 * Result of a query, completed as the messages arrive.
 */
export interface QueryResult {
  /**
   * Text actually run, with the `LIMIT` added if any.
   */
  sql: string
  /**
   * Handling of the row limit.
   */
  limit: LimitReport
  /**
   * Maximum number of rows, announced by the server (its limit, or the one
   * written by the user); `null` if unknown.
   */
  expectedRows: number | null
  /**
   * Execution time measured by the server, in microseconds.
   */
  executionUs: number
  /**
   * End of the execution (columns received), in milliseconds since the Unix
   * epoch, by the server's clock: the instant the result reflects. 0 if
   * unknown (result saved before it was recorded).
   */
  executedAt: number
  /**
   * Names of the columns.
   */
  columns: string[]
  /**
   * For each column, are its values right-aligned (numbers, dates and
   * times)?
   */
  rightAligned: boolean[]
  /**
   * Type of each column, announced by the server; empty for a result saved
   * before columns were typed.
   */
  columnTypes: ColumnTypeInfo[]
  /**
   * Rows received so far. In the interface, this array is not reactive
   * (adding thousands of rows one by one would be costly): `rowCount` signals
   * the arrival of new rows.
   */
  rows: Cell[][]
  /**
   * Number of rows received: the reactive value to watch for redrawing.
   */
  rowCount: number
  /**
   * Were rows beyond the limit discarded?
   */
  truncated: boolean
  /**
   * What the statement does to the data, from its AST.
   */
  verb: StatementVerb
  /**
   * What the statement did, as its engine reports it; its fields absent
   * until the end of the query, and when the engine does not report them.
   */
  outcome: StatementOutcome
  /**
   * Execution duration, in milliseconds.
   */
  elapsedMs: number
}

/**
 * User filter of a result tab's grid. Two forms: the global filter searches
 * the text in all the columns (`column` is `null`); the targeted filter
 * searches it in the column at the index `column` of the `SELECT`.
 */
export interface UserFilter {
  /**
   * Searched text, case-insensitive. Empty: no text to search.
   */
  text: string
  /**
   * Index of the targeted column, or `null` for the global filter.
   */
  column: number | null
}

/**
 * Layout of the grid of a tab: its saved display (`GridDisplay`) but the
 * user filter, which the tab holds (`QueryTab.filter`, `filterOpen`).
 */
export type GridLayout = Omit<GridDisplay, 'filter' | 'filter_open'>

/**
 * State of a tab given by the saved display of its grid: its layout and
 * its filter; none saved, the defaults.
 *
 * @param display Saved display, `null` or absent without one.
 */
export function savedGrid(
  display: GridDisplay | null | undefined,
): Pick<QueryTab, 'grid' | 'filter' | 'filterOpen'> {
  if (!display) {
    return { grid: null, filter: NO_FILTER, filterOpen: false }
  }
  const { filter, filter_open, ...grid } = display
  return { grid, filter, filterOpen: filter_open }
}

/**
 * User filter that keeps every row.
 */
export const NO_FILTER: Readonly<UserFilter> = Object.freeze({ text: '', column: null })

/**
 * Outcome of a statement whose engine has reported nothing yet.
 */
export const NO_OUTCOME: Readonly<StatementOutcome> = Object.freeze({
  affected: null,
  counts: Object.freeze({
    matched: null,
    changed: null,
    unchanged: null,
    inserted: null,
    replaced: null,
    deleted: null,
    ignored: null,
  }),
  inserted_id: null,
  warnings: null,
  notices: Object.freeze([]) as unknown as StatementOutcome['notices'],
})

/**
 * Configuration of the Pivoteur without any element.
 */
export const NO_PIVOT: Readonly<TabPivot> = Object.freeze({
  fields: [],
  config: { rows: [], columns: [], measures: [], filters: [] },
})

/**
 * Chart of a result that nobody has changed: the grid is shown.
 */
export const NO_CHART: Readonly<ResultChart> = Object.freeze({
  shown: false,
  settings_open: true,
  values: {},
  colors: {},
  references: [],
})

/**
 * Query of a batch, shown in its own tab.
 */
export interface QueryTab {
  /**
   * Id of the tab, unique in the session (two batches each have their query
   * number 0).
   */
  id: number
  /**
   * Number of the query's batch: only the tabs of the current batch receive
   * the server's messages.
   */
  batch: number
  /**
   * Number of the query in the batch that runs it, repeated by the server's
   * messages (0 for a refresh).
   */
  query: number
  /**
   * Number of the tab in its default label ("Résultat No 3"), from 1, given
   * by the server when the batch creates the tab: the largest number among
   * the tabs open before, plus 1. A refresh keeps it.
   */
  number: number
  /**
   * Text of the query, as split in the editor.
   */
  sql: string
  /**
   * Start of the query in the editor's text when it ran, in UTF-16 units;
   * `null` for a tab read from the saved ones, whose text may have changed.
   */
  start: number | null
  /**
   * Result, `null` as long as the columns are not received.
   */
  result: QueryResult | null
  /**
   * Error of the query.
   */
  error: Message | null
  /**
   * Character of the query where the engine places its error, counted from
   * 1; `null` without an error or a position.
   */
  errorAt: number | null
  /**
   * Has the query ended (successfully or in error)?
   */
  done: boolean
  /**
   * Did the user stop the query (error `query_interrupted`), or did the
   * reading of its saved rows fail (`saved_rows`)? The rows
   * received before the stop stay a result, cut short: no error banner, a
   * "Résultat tronqué" badge instead, and the Pivoteur and the exports take
   * them.
   */
  interrupted: boolean
  /**
   * Instant the query started (`performance.now()`), `null` as long as it waits for its turn.
   */
  startedAt: number | null
  /**
   * How far the query has gone, as its engine last told it (`progress`
   * messages, an engine with `execution_progress`); `null` before its first
   * telling, and for the other engines.
   */
  engineProgress: ExecutionProgress | null
  /**
   * Instant the columns were received (`performance.now()`): the server has
   * finished running the query and starts sending the rows. `null` before,
   * or for a query without a result.
   */
  columnsAt: number | null
  /**
   * Instant the query ended, `null` as long as it has not ended.
   */
  endedAt: number | null
  /**
   * Volume received for the query, in bytes: size of the messages of its
   * result (columns, rows, end) as they go over the WebSocket.
   */
  bytes: number
  /**
   * Pinned tab: it stays when a new batch is started.
   */
  pinned: boolean
  /**
   * Name given by the user, `null` for the default label.
   */
  name: string | null
  /**
   * State of the tab before its refresh, while the refresh runs: given back
   * if it fails or is stopped. `null` outside a refresh.
   */
  previous: PreviousRun | null
  /**
   * Why the tab cannot run its query again (refresh), given by the server
   * from the text of the query; `null` when it can.
   */
  refreshRefusal: RefreshRefusal | null
  /**
   * User filter of the tab's grid, replaced as a whole on each change.
   */
  filter: UserFilter
  /**
   * Is the form of the user filter expanded? Collapsed, the filter stays
   * applied.
   */
  filterOpen: boolean
  /**
   * Layout of the tab's grid (widths and order of its columns, sort,
   * scroll), saved with the filter and replaced as a whole on each change
   * (`gridDisplay.ts`); `null` as long as none was saved.
   */
  grid: GridLayout | null
  /**
   * Configuration of the Pivoteur of the tab, saved with it and replaced as a
   * whole on each change (`PivotPanel.vue`).
   */
  pivot: TabPivot
  /**
   * Chart of the tab, saved with it and replaced as a whole on each change.
   */
  chart: ResultChart
  /**
   * Rows of an ended query still to receive: after `resume`
   * (`resumed_rows`), or to read from the chunks of a saved tab
   * (`saved_rows`); `null` otherwise. Until they are all there, the query
   * counts as running: the grid and the Pivoteur follow them, the exports
   * wait for them.
   */
  awaitedRows: number | null
}

/**
 * State of a tab's run: what a refresh replaces.
 */
export type TabRun = Pick<
  QueryTab,
  | 'result'
  | 'error'
  | 'errorAt'
  | 'done'
  | 'interrupted'
  | 'startedAt'
  | 'engineProgress'
  | 'columnsAt'
  | 'endedAt'
  | 'bytes'
>

/**
 * State of a tab before its refresh.
 */
export interface PreviousRun extends TabRun {
  /**
   * Has the user stopped the refresh? Its failure then leaves the tab
   * exactly as it was, without an error.
   */
  stopped: boolean
}

/**
 * Whole state of a session.
 */
export interface SessionState {
  /**
   * Stage of the session.
   */
  status: SessionStatus
  /**
   * Identity of the target server, known once the session is ready.
   */
  server: SourceInfo | null
  /**
   * Current namespace on the target server (it changes with `USE`), from
   * the outermost level to the innermost one: `["shop"]` for a MySQL
   * database, `[]` if none.
   */
  namespace: Namespace
  /**
   * State of the transaction of the session's connection: none, open, or
   * failed (`docs/roadmaps/POSTGRESQL.md`, decision 51). Told by the server
   * at the end of each batch; none once the WebSocket closes, until a
   * `ready` tells it again.
   */
  transaction: TransactionState
  /**
   * Databases attached to the session's connection, told by the server
   * each time a request changes them; `null` until then.
   */
  databases: AttachedDatabase[] | null
  /**
   * Last copy of a database into a file, told by the server; `null` if
   * none.
   */
  backedUp: { alias: string; location: DatabaseLocation } | null
  /**
   * Tabs: the pinned ones of the previous batches, then the queries of the current batch.
   */
  tabs: QueryTab[]
  /**
   * Number of the current batch (0 before the first one).
   */
  batch: number
  /**
   * Cell of a notebook that the current batch runs, `null` in an editor and
   * before the first batch.
   */
  cell: number | null
  /**
   * Id of the next tab created.
   */
  nextTabId: number
  /**
   * Last error of the session itself (connection, invalid request).
   */
  error: Message | null
  /**
   * Is the list of the editor's saved tabs being read? The interface then
   * shows a loading indicator in their place; their rows are read after,
   * in the background.
   */
  loading: boolean
  /**
   * Ids of the tabs whose refresh waits for the end of the running batch, in
   * the order they were asked for.
   */
  refreshQueue: number[]
  /**
   * Did a schema statement (`CREATE`, `ALTER`, `DROP`, `RENAME`...) succeed
   * since the object navigator last read the catalog? `schemaChangeSettled`
   * tells when to read it again.
   */
  schemaChanged: boolean
}

/**
 * Rows of a saved tab, read from one of its chunks: received as those of a
 * query, through the same grouping as the server's messages.
 */
export interface SavedRows {
  type: 'saved_rows'
  /**
   * Tab read. A tab taken back by `resume` meanwhile is another object, with
   * the same id: these rows no longer find it.
   */
  tab: QueryTab
  /**
   * Rows of the chunk, in their order.
   */
  rows: Cell[][]
  /**
   * Is it the last chunk of the tab? Its rows are then all there.
   */
  last: boolean
  /**
   * Did the reading fail? The rows read so far stay, as a result cut short
   * (`interrupted`).
   */
  cut: boolean
}

/**
 * Message the state of a session receives: from the server, or rows of a
 * saved tab.
 */
export type SessionMessage = ServerMessage | SavedRows

/**
 * Creates the state of a session that is opening.
 */
export function initialState(): SessionState {
  return {
    status: 'connecting',
    server: null,
    namespace: [],
    transaction: 'none',
    databases: null,
    backedUp: null,
    tabs: [],
    batch: 0,
    cell: null,
    nextTabId: 1,
    error: null,
    loading: false,
    refreshQueue: [],
    schemaChanged: false,
  }
}

/**
 * Is a schema change ready to show in the object navigator? The session must
 * be at rest: its batch is over, and no transaction is open, as the catalog is
 * read apart from the session and sees a change only once it is committed (a
 * rollback gives it the old schema back, which the new reading shows as well).
 *
 * @param state State of the session.
 */
export function schemaChangeSettled(state: SessionState): boolean {
  return state.schemaChanged && state.status === 'ready' && state.transaction === 'none'
}
