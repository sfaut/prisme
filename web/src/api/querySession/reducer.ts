/**
 * Changes of the state of a query session: by each message of the server
 * (`applyMessage`), the further results of a statement in tabs of their
 * own and the tabs of a session taken back where it stands included
 * (`resumedTab`), and by the actions of the user (a batch, a
 * refresh, a tab closed). It depends neither on Vue nor on the WebSocket.
 */

import type { BatchQuery } from '../generated/BatchQuery'
import type { ResumedQuery } from '../generated/ResumedQuery'
import type { ErrorDetail } from '../generated/ErrorDetail'
import { type Message, describe } from '../messages'
import { savedTab } from './saved'
import {
  type Cell,
  NO_FILTER,
  NO_OUTCOME,
  NO_CHART,
  NO_PIVOT,
  type QueryTab,
  type SessionMessage,
  type SessionState,
  type TabRun,
  savedGrid,
} from './state'

/**
 * Tab of a query of the last batch, before its first message: a query of
 * `batch`, or a further result of a statement (`next_result`).
 *
 * @param state State of the session, which numbers the tabs of a session
 *     that does not save its results.
 * @param query Query, as the server announced it.
 */
function newTab(
  state: SessionState,
  query: Pick<
    BatchQuery,
    'query' | 'tab' | 'ordinal' | 'sql' | 'grid' | 'pivot' | 'chart' | 'refresh_refusal'
  > &
    Pick<QueryTab, 'start'>,
): QueryTab {
  return {
    id: query.tab > 0 ? query.tab : state.nextTabId++,
    batch: state.batch,
    query: query.query,
    // A session that does not save its results numbers nothing.
    number: query.ordinal > 0 ? query.ordinal : query.query + 1,
    sql: query.sql,
    start: query.start,
    result: null,
    error: null,
    errorAt: null,
    done: false,
    interrupted: false,
    startedAt: null,
    engineProgress: null,
    columnsAt: null,
    endedAt: null,
    bytes: 0,
    pinned: false,
    name: null,
    previous: null,
    refreshRefusal: query.refresh_refusal ?? null,
    ...savedGrid(query.grid),
    pivot: query.pivot ?? NO_PIVOT,
    chart: query.chart ?? NO_CHART,
    awaitedRows: null,
  }
}

/**
 * Updates the state with a message of the server, or with rows of a saved
 * tab.
 *
 * Changes `state` in place: the rows are added to the existing array, without
 * copying a result that can count thousands of rows.
 *
 * @param state State of the session.
 * @param message Message received from the server, or rows read from a chunk.
 * @param now Instant of reception, to measure the duration of the queries.
 * @param bytes
 *     Size of the message in bytes, counted in the volume received by its
 *     query (columns, rows and end of a result).
 */
export function applyMessage(
  state: SessionState,
  message: SessionMessage,
  now: number = performance.now(),
  bytes: number = 0,
): void {
  if (message.type === 'columns' || message.type === 'rows' || message.type === 'done') {
    const tab = tabOf(state, message.query)
    if (tab) {
      tab.bytes += bytes
    }
  }
  switch (message.type) {
    case 'ready':
      state.status = 'ready'
      state.server = message.server
      state.namespace = message.namespace
      state.transaction = message.transaction
      break
    case 'batch': {
      state.cell = message.cell?.id ?? null
      // A refreshed tab is already in the batch.
      const fresh = message.queries.filter((query) => !tabOf(state, query.query))
      if (fresh.length > 0) {
        // The tabs of the previous batches leave with the arrival of the new
        // ones, except the pinned ones and those of this batch (refreshed).
        state.tabs = [
          ...state.tabs.filter((tab) => tab.pinned || tab.batch === state.batch),
          ...fresh.map((query) => newTab(state, query)),
        ]
      }
      break
    }
    case 'next_result': {
      // A further result of a statement: a tab of its own, after the others.
      const statement = tabOf(state, message.statement)
      if (statement && !tabOf(state, message.query)) {
        state.tabs.push(
          newTab(state, {
            query: message.query,
            tab: message.tab,
            ordinal: message.ordinal,
            sql: statement.sql,
            start: statement.start,
            refresh_refusal: statement.refreshRefusal ?? undefined,
          }),
        )
      }
      break
    }
    case 'started': {
      const tab = tabOf(state, message.query)
      if (tab) {
        tab.startedAt = now
      }
      break
    }
    case 'columns': {
      const tab = tabOf(state, message.query)
      if (tab) {
        tab.columnsAt = now
        tab.result = {
          sql: message.sql,
          limit: message.limit,
          expectedRows: message.expected_rows,
          executionUs: message.execution_us,
          executedAt: message.executed_at,
          columns: message.columns,
          rightAligned: message.right_aligned,
          columnTypes: message.types,
          rows: [],
          rowCount: 0,
          truncated: false,
          verb: 'other',
          outcome: NO_OUTCOME,
          elapsedMs: 0,
        }
      }
      break
    }
    case 'progress': {
      const tab = tabOf(state, message.query)
      // A telling that arrives after the end of its query is late.
      if (tab && !tab.done) {
        tab.engineProgress = message.progress
      }
      break
    }
    case 'rows': {
      const result = tabOf(state, message.query)?.result
      if (result) {
        result.rows.push(...message.rows)
        result.rowCount = result.rows.length
      }
      break
    }
    case 'done': {
      const tab = tabOf(state, message.query)
      if (tab) {
        tab.done = true
        tab.endedAt = now
        tab.previous = null
        if (tab.result) {
          tab.result.truncated = message.truncated
          tab.result.verb = message.verb
          tab.result.outcome = message.outcome
          tab.result.elapsedMs = message.elapsed_ms
        }
      }
      state.namespace = message.namespace
      if (message.verb === 'schema') {
        state.schemaChanged = true
      }
      break
    }
    case 'error': {
      if (message.query !== null) {
        const tab = tabOf(state, message.query)
        const text = describe(message.detail, tab?.sql)
        const at = errorPosition(message.detail)
        if (tab?.previous) {
          endRefresh(tab, text, at)
        } else if (tab) {
          tab.error = text
          tab.errorAt = at
          tab.done = true
          tab.interrupted = message.detail.code === 'query_interrupted'
          tab.endedAt = now
        }
        break
      }
      state.error = describe(message.detail)
      // The session refused the request: a refresh in it did not run.
      for (const tab of state.tabs) {
        if (tab.batch === state.batch) {
          endRefresh(tab, null)
        }
      }
      // Before `ready`, the error is that of the connection to the target
      // server: the server then closes the session.
      state.status = state.status === 'connecting' ? 'closed' : 'ready'
      break
    }
    case 'batch_done':
      state.status = 'ready'
      break
    case 'namespace':
      state.namespace = message.namespace
      break
    case 'transaction':
      state.transaction = message.state
      break
    case 'databases':
      state.databases = message.databases
      break
    case 'backed_up':
      state.backedUp = { alias: message.alias, location: message.location }
      break
    case 'resume':
      state.cell = message.cell ?? null
      if (state.cell !== null) {
        // The queries of a cell share its run, their id: none was shown yet.
        state.tabs = []
      }
      resumeBatch(state, message.queries, message.running, now)
      break
    case 'resumed_rows': {
      const tab = tabOf(state, message.query)
      if (tab) {
        receiveRows(tab, message.rows, false)
      }
      break
    }
    case 'saved_rows':
      if (state.tabs.includes(message.tab)) {
        // Cut short, the rows read stay a result, as those of a query stopped.
        message.tab.interrupted ||= message.cut
        receiveRows(message.tab, message.rows, message.last)
      }
      break
  }
}

/**
 * Adds rows to the result of an ended query whose rows are still arriving
 * (`awaitedRows`): taken back by `resume`, or read from its chunks. Once they
 * are all there, the query counts as ended.
 *
 * @param tab Tab of the query.
 * @param rows Rows received, in their order.
 * @param last Are they the last ones, whatever their number?
 */
export function receiveRows(tab: QueryTab, rows: Cell[][], last: boolean): void {
  const result = tab.result
  if (!result) {
    return
  }
  result.rows.push(...rows)
  result.rowCount = result.rows.length
  if (tab.awaitedRows !== null && (last || result.rowCount >= tab.awaitedRows)) {
    tab.awaitedRows = null
    tab.done = true
  }
}

/**
 * Takes back the last batch of the session, received when reattaching to it:
 * it becomes the current batch, and each query finds its tab again (same id:
 * name and pinning are kept), or gets a new one.
 *
 * @param state State of the session.
 * @param queries Queries of the batch, where they stand.
 * @param running Is the batch still running?
 * @param now Instant of reception, to place the start of the queries.
 */
function resumeBatch(
  state: SessionState,
  queries: ResumedQuery[],
  running: boolean,
  now: number,
): void {
  state.batch++
  if (running) {
    state.status = 'running'
  }
  for (const query of queries) {
    const index = state.cell === null ? state.tabs.findIndex((tab) => tab.id === query.tab) : -1
    const tab = resumedTab(query, state.batch, now, index < 0 ? undefined : state.tabs[index])
    if (index < 0) {
      state.tabs.push(tab)
    } else {
      state.tabs[index] = tab
    }
  }
}

/**
 * Ends a failed refresh: the tab gets back its state from before the refresh,
 * with the error above its result, unless the user stopped it. Without effect
 * outside a refresh.
 *
 * @param tab Refreshed tab.
 * @param error Failure message, `null` for none.
 * @param errorAt Character of the query where the engine places the error.
 */
export function endRefresh(
  tab: QueryTab,
  error: Message | null,
  errorAt: number | null = null,
): void {
  if (tab.previous === null) {
    return
  }
  const { stopped, ...run } = tab.previous
  Object.assign(tab, run)
  if (!stopped && error !== null) {
    tab.error = error
    tab.errorAt = errorAt
  }
  tab.previous = null
}

/**
 * State of a tab's run, to keep before its refresh.
 *
 * @param tab Tab of the query.
 */
export function runOf(tab: QueryTab): TabRun {
  const { result, error, errorAt, done, interrupted } = tab
  const { startedAt, engineProgress, columnsAt, endedAt, bytes } = tab
  return {
    result,
    error,
    errorAt,
    done,
    interrupted,
    startedAt,
    engineProgress,
    columnsAt,
    endedAt,
    bytes,
  }
}

/**
 * Tab of the query number `query` of the current batch.
 *
 * @param state State of the session.
 * @param query Number of the query.
 */
export function tabOf(state: SessionState, query: number): QueryTab | undefined {
  return state.tabs.find((tab) => tab.batch === state.batch && tab.query === query)
}

/**
 * Records the start of a batch in the state. The tabs of the previous batch
 * stay shown until the server announces the new ones (`batch` message), which
 * replace them at once, except the pinned ones: the tab bar does not empty
 * and fill again at each run.
 *
 * @param state State of the session.
 */
export function startBatch(state: SessionState): void {
  state.status = 'running'
  state.batch++
  state.error = null
}

/**
 * Records the start of a tab's refresh in the state: a batch of its own, in
 * which the tab, kept, runs its query again. Its current state is kept until
 * the refresh succeeds.
 *
 * @param state State of the session.
 * @param tab Refreshed tab.
 */
export function startRefresh(state: SessionState, tab: QueryTab): void {
  state.status = 'running'
  state.batch++
  state.error = null
  tab.previous = { ...(tab.previous ?? runOf(tab)), stopped: false }
  Object.assign(tab, {
    batch: state.batch,
    query: 0,
    result: null,
    error: null,
    errorAt: null,
    done: false,
    interrupted: false,
    startedAt: null,
    engineProgress: null,
    columnsAt: null,
    endedAt: null,
    bytes: 0,
  })
}

/**
 * Character of its query where the engine places an error, counted from 1;
 * `null` when the engine gives none.
 *
 * @param detail What went wrong.
 */
function errorPosition(detail: ErrorDetail): number | null {
  return detail.code === 'query_failed' && detail.cause.source === 'engine'
    ? (detail.cause.position ?? null)
    : null
}

/**
 * Removes a tab from the state, and from the refresh queue.
 *
 * @param state State of the session.
 * @param id Id of the tab.
 * @returns The removed tab, absent if it did not exist.
 */
export function removeTab(state: SessionState, id: number): QueryTab | undefined {
  const tab = state.tabs.find((item) => item.id === id)
  state.tabs = state.tabs.filter((item) => item.id !== id)
  state.refreshQueue = state.refreshQueue.filter((item) => item !== id)
  return tab
}

/**
 * Interface tab of a query of the batch taken back when reattaching to the
 * session. It belongs to the current batch: the next messages complete it,
 * starting with the rows received so far (`resumed_rows`); an ended query
 * waits for them before counting as ended. For an unfinished query, its
 * start and the reception of its columns are placed from the elapsed time
 * measured by the server. A refresh keeps the state of the tab already shown,
 * until it succeeds.
 *
 * @param query Resumed query.
 * @param batch Number of the current batch.
 * @param now Instant of reception (`performance.now()`).
 * @param existing
 *     Tab already shown for this query, whose name, pinning, number, user
 *     filter, layout of the grid, configuration of the Pivoteur and chart it
 *     keeps.
 */
export function resumedTab(
  query: ResumedQuery,
  batch: number,
  now: number,
  existing?: QueryTab,
): QueryTab {
  const tab = savedTab(
    {
      id: query.tab,
      query: query.query,
      ordinal: query.ordinal,
      sql: query.sql,
      name: existing?.name ?? '',
      pinned: existing?.pinned ?? false,
      pivot: existing?.pivot ?? NO_PIVOT,
      chart: existing?.chart ?? NO_CHART,
      grid: null,
      result: query.result,
      chunks: 0,
      refresh_refusal: query.refresh_refusal,
    },
    [],
  )
  tab.batch = batch
  tab.number = existing?.number ?? query.ordinal
  tab.filter = existing?.filter ?? NO_FILTER
  tab.filterOpen = existing?.filterOpen ?? false
  tab.grid = existing?.grid ?? null
  if (!query.result.done) {
    const since = (microseconds: number | null) =>
      microseconds === null ? null : now - microseconds / 1000
    tab.startedAt = since(query.started_us_ago)
    tab.columnsAt = since(query.columns_us_ago)
  }
  if (query.refresh && existing) {
    tab.previous = existing.previous ?? { ...runOf(existing), stopped: false }
    if (tab.done) {
      if (tab.error === null) {
        tab.previous = null
      } else {
        endRefresh(tab, tab.error)
      }
    }
  }
  if (tab.done && tab.previous === null && tab.result !== null && query.resumed_rows > 0) {
    tab.done = false
    tab.awaitedRows = query.resumed_rows
  }
  return tab
}
