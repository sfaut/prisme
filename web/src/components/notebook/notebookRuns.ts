/**
 * Runs of the cells of a notebook (`docs/roadmaps/NOTEBOOK.md`, section 7):
 * one query session per source of its cells, a connection or the results of the
 * notebook, opened by the first run on it, and the result of each cell.
 *
 * The cells of one source run one after the other, on its session: those
 * that wait are known by the page alone, and a page closed forgets them. Two
 * sources run at the same time.
 *
 * A cell shows the result of its last run that has one: a run that fails, or
 * stopped before its columns, leaves the former one, with the error. A cell
 * whose result is folded holds no row: they are read again from the server
 * when it unfolds, without running anything.
 */

import {
  type EffectScope,
  computed,
  effectScope,
  markRaw,
  onScopeDispose,
  reactive,
  shallowReactive,
  watch,
} from 'vue'

import { errorMessage } from '@/api/errorMessage'
import type { CellRun } from '@/api/generated/CellRun'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { type Message, describe, plain } from '@/api/messages'
import { listRuns, readRunRows } from '@/api/notebooks'
import { type NotebookSource, useQuerySession } from '@/api/querySession'
import { receiveRows } from '@/api/querySession/reducer'
import {
  type BatchProgress,
  batchProgress,
  failed,
  memoryEstimate,
  showsGrid,
} from '@/api/querySession/selectors'
import { type QueryTab, savedGrid, schemaChangeSettled } from '@/api/querySession/state'
import { notify } from '@/components/ui/toasts'
import { i18n } from '@/i18n'
import { type CatalogSchema, useCatalogStore } from '@/stores/catalog'
import { useConnectionsStore } from '@/stores/connections'

import { needsRows } from './chartSource'
import { pageCount, representative, runTab } from './runTab'

/**
 * Time left to a cell that folds to close on its rows before they are freed, in
 * milliseconds: longer than its transition (`NotebookCellFrame.vue`).
 */
const CLOSING_MS = 500

/**
 * State of a cell: that of its last run.
 *
 * - `never`: it never ran;
 * - `waiting`: it waits for the cell that runs on its connection;
 * - `running`: it runs;
 * - `success`, `error`, `stopped`: how its last run ended.
 */
export type CellState = 'never' | 'waiting' | 'running' | 'success' | 'error' | 'stopped'

/**
 * What the page knows of the runs of a cell.
 */
export interface CellResult {
  /**
   * State of the cell.
   */
  state: CellState
  /**
   * Run whose result the cell keeps, as the server has it; `null` without
   * one.
   */
  run: CellRun | null
  /**
   * Its result, `null` when it is folded or without one.
   */
  tab: QueryTab | null
  /**
   * Why the last run failed, `null` unless it did.
   */
  error: Message | null
  /**
   * Query that failed in the last run of this page, which gives the place of
   * its error in the text.
   */
  failed: QueryTab | null
  /**
   * Did the last run fail before the server kept a trace of it (source out of
   * reach, text refused, session lost)?
   */
  refused: boolean
}

/**
 * What the end of a run changes.
 */
type Ending = Pick<CellResult, 'state' | 'error' | 'failed' | 'refused'>

/**
 * Cell to run, with who waits for its end.
 */
interface Job {
  /**
   * The cell.
   */
  cell: NotebookCell
  /**
   * Tells how it ended.
   */
  ended: (state: CellState) => void
}

/**
 * Session of a source, and the cells it runs.
 */
interface Channel {
  /**
   * The session.
   */
  session: ReturnType<typeof useQuerySession>
  /**
   * Cell that runs, `null` for none.
   */
  current: Job | null
  /**
   * Cells that wait, in their order.
   */
  queue: Job[]
  /**
   * Its lifetime: the session closes at its end.
   */
  scope: EffectScope
}

/**
 * Result of a cell that never ran.
 */
function noResult(): CellResult {
  return { state: 'never', run: null, tab: null, error: null, failed: null, refused: false }
}

/**
 * Where a cell runs, `null` as long as no source is chosen.
 *
 * @param cell Cell.
 */
export function sourceOf(cell: NotebookCell): NotebookSource | null {
  return cell.source?.kind === 'notebook' ? 'results' : (cell.source?.connection_id ?? null)
}

/**
 * Runs of the cells of a notebook, for the component that shows it: its
 * sessions close with it.
 *
 * @param notebookId Id of the notebook.
 * @param cells Cells of the notebook.
 * @param activeId Id of the active cell, whose rows are read first.
 */
export function useNotebookRuns(
  notebookId: number,
  cells: () => NotebookCell[],
  activeId: () => number | null,
) {
  const { t } = i18n.global
  const catalog = useCatalogStore()
  const connections = useConnectionsStore()
  const scope: EffectScope = effectScope()

  /**
   * Sessions open, by source.
   */
  const channels = shallowReactive(new Map<NotebookSource, Channel>())

  /**
   * Results of the cells, by id.
   */
  const results = reactive(new Map<number, CellResult>())

  /**
   * Cells run together, from the first one launched while nothing ran: the
   * progress of the notebook is theirs.
   */
  const launched = reactive(new Set<number>())

  /**
   * Result of a cell.
   *
   * @param cellId Id of the cell.
   */
  function of(cellId: number): CellResult {
    let result = results.get(cellId)
    if (!result) {
      results.set(cellId, noResult())
      result = results.get(cellId)!
    }
    return result
  }

  /**
   * Is the result of a cell folded, and drawn by no chart?
   *
   * @param cell Cell.
   */
  function folded(cell: NotebookCell): boolean {
    return !needsRows(cell, cells())
  }

  /**
   * Queries of a cell that runs, none otherwise.
   *
   * @param cellId Id of the cell.
   */
  function runningTabs(cellId: number): QueryTab[] {
    for (const channel of channels.values()) {
      if (channel.current?.cell.id === cellId) {
        const { state } = channel.session
        return state.tabs.filter((tab) => tab.batch === state.batch)
      }
    }
    return []
  }

  /**
   * What a cell shows: the result being received as soon as it has columns,
   * else the one it keeps, else the run going on.
   *
   * @param cellId Id of the cell.
   */
  function shown(cellId: number): QueryTab | null {
    const live = representative(runningTabs(cellId))
    const kept = results.get(cellId)?.tab ?? null
    return live !== null && (showsGrid(live) || kept === null) ? live : kept
  }

  /**
   * Progress of a cell that runs, `null` otherwise.
   *
   * @param cellId Id of the cell.
   */
  function progressOf(cellId: number): BatchProgress | null {
    for (const channel of channels.values()) {
      if (channel.current?.cell.id === cellId) {
        return batchProgress(channel.session.state)
      }
    }
    return null
  }

  /**
   * Progress of the cells run together: while one runs or waits, the mean of
   * their shares; then how they ended. `null` before the first run.
   */
  const progress = computed<BatchProgress | null>(() => {
    const states = [...launched].map((id) => ({ id, state: results.get(id)?.state ?? 'never' }))
    if (states.length === 0) {
      return null
    }
    const running = states.filter(({ state }) => state === 'running')
    if (running.length > 0 || states.some(({ state }) => state === 'waiting')) {
      const stages = running.map(({ id }) => progressOf(id))
      const ended = states.filter(({ state }) => state !== 'running' && state !== 'waiting').length
      const shares = stages.reduce((sum, stage) => sum + (stage?.fraction ?? 0), ended)
      const known = ended > 0 || stages.some((stage) => stage?.fraction != null)
      return {
        progress: stages.some((stage) => stage?.progress === 'loading') ? 'loading' : 'executing',
        fraction: known ? shares / states.length : null,
      }
    }
    const worst = (['error', 'stopped'] as const).find((kind) =>
      states.some(({ state }) => state === kind),
    )
    return { progress: worst ?? 'done', fraction: 1 }
  })

  /**
   * Memory the results shown take in the page, in bytes, estimated.
   */
  const memory = computed(() => {
    let bytes = 0
    for (const cell of cells()) {
      const tab = shown(cell.id)
      bytes += tab === null ? 0 : memoryEstimate(tab)
    }
    return bytes
  })

  /**
   * Results of the cells as a schema, for the completion of the cells that
   * read them.
   */
  const catalogOfResults = computed<CatalogSchema>(() => ({
    name: 'results',
    namespace: ['results'],
    system: false,
    comment: '',
    objects: cells().flatMap((cell) => {
      const run = results.get(cell.id)?.run
      if (!run || run.outcome !== 'success' || run.columns.length === 0) {
        return []
      }
      const columns = run.columns.map((column) => ({
        name: column.name,
        column_type: column.type_info.name,
        nullable: true,
        key: '',
        auto_increment: false,
        comment: '',
      }))
      const details = { table: cell.name, columns, indexes: [], foreign_keys: [], triggers: [] }
      return [
        {
          name: cell.name,
          kind: 'table' as const,
          rows: run.row_count,
          enabled: null,
          comment: '',
          details,
        },
      ]
    }),
  }))

  /**
   * Largest number of rows of the results shown, which sets the width of the
   * gutters.
   */
  const largest = computed(() =>
    Math.max(0, ...cells().map((cell) => shown(cell.id)?.result?.rowCount ?? 0)),
  )

  /**
   * Sources whose session has a transaction open.
   */
  const transactions = computed(() =>
    [...channels]
      .filter(([, { session }]) => session.state.transaction !== 'none')
      .map(([source, { session }]) => ({
        source,
        failed: session.state.transaction === 'failed',
      })),
  )

  /**
   * Session of a source, opened if it is not.
   *
   * @param source Source.
   */
  function channelOf(source: NotebookSource): Channel {
    const open = channels.get(source)
    if (open) {
      return open
    }
    const own = scope.run(() => effectScope())!
    return own.run(() => {
      const session = useQuerySession({ notebookId, source }, null)
      const channel: Channel = shallowReactive({ session, current: null, queue: [], scope: own })
      channels.set(source, channel)
      const { state } = session
      // At once: what a batch leaves is read before the next one starts.
      watch(
        () => state.status,
        (status, before) => follow(channel, status === 'closed' && before === 'connecting'),
        { flush: 'sync' },
      )
      // The grid opens with the display of its cell.
      watch(
        () => state.tabs.length,
        () => {
          const grid = channel.current?.cell.display?.grid
          for (const tab of grid ? state.tabs : []) {
            if (tab.grid === null) {
              Object.assign(tab, savedGrid(grid))
            }
          }
        },
        { flush: 'sync' },
      )
      watch(
        () => schemaChangeSettled(state),
        (settled) => {
          if (settled) {
            state.schemaChanged = false
            if (source !== 'results') {
              void catalog.refresh(source)
            }
          }
        },
      )
      // The session of a connection changed, or deleted, ends.
      watch(
        () => (source === 'results' ? 0 : connections.versions[source]),
        () => {
          channels.delete(source)
          own.stop()
          const error = describe({ code: 'session_closed' })
          for (const job of [...(channel.current ? [channel.current] : []), ...channel.queue]) {
            end(job, { state: 'error', error, failed: null, refused: true })
          }
        },
      )
      return channel
    })!
  }

  /**
   * Follows the stage of a session: a cell taken back after a reload runs
   * again on the page, the end of a batch is that of its cell, and the next
   * one starts.
   *
   * @param channel Session, and its cells.
   * @param unreachable Did the session fail to open?
   */
  function follow(channel: Channel, unreachable: boolean): void {
    const { state } = channel.session
    if (state.status === 'running') {
      const cell = cells().find((candidate) => candidate.id === state.cell)
      if (channel.current === null && cell) {
        channel.current = { cell, ended: () => {} }
        of(cell.id).state = 'running'
        launched.add(cell.id)
      }
      return
    }
    if (state.status === 'connecting') {
      return
    }
    if (channel.current !== null) {
      settle(channel)
    } else if ([...results.values()].some((result) => result.state === 'running')) {
      // The run seen at the opening may have ended before the session was
      // reached.
      void readRuns()
    }
    if (unreachable) {
      const error = state.error
      state.error = null
      for (const job of channel.queue.splice(0)) {
        end(job, { state: 'error', error, failed: null, refused: true })
      }
      return
    }
    queueMicrotask(() => startNext(channel))
  }

  /**
   * Starts the next cell that waits, once its session is ready.
   *
   * @param channel Session, and its cells.
   */
  function startNext(channel: Channel): void {
    const { session } = channel
    if (channel.current !== null || channel.queue.length === 0) {
      return
    }
    if (session.state.status === 'closed') {
      session.reopen()
    }
    if (session.state.status !== 'ready') {
      return
    }
    const job = channel.queue.shift()!
    channel.current = job
    of(job.cell.id).state = 'running'
    session.run(job.cell.text, { cell: job.cell.id })
    if ((session.state.status as string) !== 'running') {
      // Refused before it left (text too large).
      settle(channel)
      startNext(channel)
    }
  }

  /**
   * Ends the cell that ran, from what its batch leaves.
   *
   * @param channel Session whose batch ended.
   */
  function settle(channel: Channel): void {
    const { state } = channel.session
    const job = channel.current!
    const tabs = runningTabs(job.cell.id)
    channel.current = null
    const result = of(job.cell.id)
    const tab = representative(tabs)
    const refused = state.error
    state.tabs = []
    state.error = null
    if (tab === null || !tab.done) {
      const error = refused ?? describe({ code: 'session_closed' })
      end(job, { state: 'error', error, failed: null, refused: true })
    } else if (failed(tab)) {
      end(job, { state: 'error', error: tab.error, failed: tab, refused: false })
    } else {
      if (!tab.interrupted || showsGrid(tab)) {
        result.tab = folded(job.cell) ? null : tab
      }
      end(job, {
        state: tab.interrupted ? 'stopped' : 'success',
        error: null,
        failed: null,
        refused: false,
      })
    }
    void readRuns()
  }

  /**
   * Gives the end of its run to a cell, and to who waits for it.
   *
   * @param job Cell that ran.
   * @param change What its run leaves.
   */
  function end(job: Job, change: Ending): void {
    Object.assign(of(job.cell.id), change)
    job.ended(change.state)
  }

  /**
   * Is a cell running, or waiting?
   *
   * @param cellId Id of the cell.
   */
  function busy(cellId: number): boolean {
    const state = results.get(cellId)?.state
    return state === 'running' || state === 'waiting'
  }

  /**
   * Runs a cell, after those that run or wait on its source. Without
   * effect on a cell that runs or waits already, or without a source.
   *
   * @param cell Cell.
   * @returns How it ended, once it has.
   */
  function run(cell: NotebookCell): Promise<CellState> {
    const source = sourceOf(cell)
    if (source === null || cell.text.trim() === '' || busy(cell.id)) {
      return Promise.resolve(of(cell.id).state)
    }
    if (![...launched].some(busy)) {
      launched.clear()
    }
    markWaiting(cell.id)
    return enqueue(cell, source)
  }

  /**
   * Shows that a cell waits for its run.
   *
   * @param cellId Id of the cell.
   */
  function markWaiting(cellId: number): void {
    launched.add(cellId)
    Object.assign(of(cellId), {
      state: 'waiting',
      error: null,
      failed: null,
      refused: false,
    } satisfies Ending)
  }

  /**
   * Puts a cell that waits in the queue of its source.
   *
   * @param cell Cell.
   * @param source Its source.
   * @returns How it ended, once it has.
   */
  function enqueue(cell: NotebookCell, source: NotebookSource): Promise<CellState> {
    const channel = channelOf(source)
    return new Promise((ended) => {
      channel.queue.push({ cell, ended })
      startNext(channel)
    })
  }

  /**
   * Cells run together that wait for those they read, not in a queue yet.
   */
  const held = new Set<number>()

  /**
   * Runs cells together, each one after those it reads: those of a connection
   * go to its queue at once, those on the notebook follow one another, as a
   * cell may use a table that another one creates there. A cell that reads one
   * which did not succeed does not run, and says so.
   *
   * @param order Cells, each one after those it reads.
   * @param reads Cells that a cell reads.
   */
  function runAll(order: NotebookCell[], reads: (cellId: number) => NotebookCell[]): void {
    launched.clear()
    const ends = new Map<number, Promise<CellState>>()
    let before: Promise<unknown> = Promise.resolve()
    for (const cell of order) {
      const source = sourceOf(cell)
      if (source === null || cell.text.trim() === '' || busy(cell.id)) {
        continue
      }
      markWaiting(cell.id)
      if (source !== 'results') {
        ends.set(cell.id, enqueue(cell, source))
        continue
      }
      held.add(cell.id)
      const former = before
      const end = (async () => {
        await former
        for (const read of reads(cell.id)) {
          const state = await ends.get(read.id)
          if (held.has(cell.id) && state !== undefined && state !== 'success') {
            held.delete(cell.id)
            const error = plain(t('notebook.skipped', { name: read.name }))
            Object.assign(of(cell.id), { state: 'error', error, refused: true })
            return 'error'
          }
        }
        return held.delete(cell.id) ? enqueue(cell, source) : of(cell.id).state
      })()
      ends.set(cell.id, end)
      before = end
    }
  }

  /**
   * Stops the cells that run, and those that wait.
   */
  function stopAll(): void {
    // Those that wait first: the end of a run starts the next one.
    const cellsOf = (state: CellState) =>
      [...results].filter(([, result]) => result.state === state).map(([id]) => id)
    for (const id of [...cellsOf('waiting'), ...cellsOf('running')]) {
      stop(id)
    }
  }

  /**
   * Gives back its former state to a cell that waited.
   *
   * @param cellId Id of the cell.
   */
  function release(cellId: number): Ending {
    launched.delete(cellId)
    const state = of(cellId).run?.outcome ?? 'never'
    // The error of the attempt before comes back.
    void readRuns()
    return { state, error: null, failed: null, refused: false }
  }

  /**
   * Stops a cell: its run, or its wait, which leaves it as it was.
   *
   * @param cellId Id of the cell.
   */
  function stop(cellId: number): void {
    if (held.delete(cellId)) {
      Object.assign(of(cellId), release(cellId))
      return
    }
    for (const channel of channels.values()) {
      if (channel.current?.cell.id === cellId) {
        channel.session.cancel()
        return
      }
      const index = channel.queue.findIndex((job) => job.cell.id === cellId)
      if (index >= 0) {
        const [job] = channel.queue.splice(index, 1)
        end(job!, release(cellId))
        return
      }
    }
  }

  /**
   * Results whose rows are to be read, by cell, with the rank of the next
   * page.
   */
  const readings = new Map<number, { run: CellRun; tab: QueryTab; page: number }>()

  /**
   * Are the rows being read?
   */
  let reading = false

  /**
   * Reads the rows of the results that wait, a page at a time, those of the
   * active cell first. A result replaced or folded meanwhile is left.
   */
  async function readRows(): Promise<void> {
    if (reading) {
      return
    }
    reading = true
    while (readings.size > 0 && scope.active) {
      const cellId = readings.has(activeId() ?? 0) ? activeId()! : [...readings.keys()][0]!
      const { run, tab, page } = readings.get(cellId)!
      const last = page + 1 >= pageCount(run)
      try {
        const rows = await readRunRows(notebookId, run.id, page)
        if (readings.get(cellId)?.tab === tab) {
          receiveRows(tab, rows, last)
          readings.get(cellId)!.page++
          if (last) {
            readings.delete(cellId)
          }
        }
      } catch (failure) {
        if (readings.get(cellId)?.tab === tab) {
          readings.delete(cellId)
          tab.interrupted = true
          receiveRows(tab, [], true)
          notify(errorMessage(failure), 'error')
        }
      }
    }
    reading = false
  }

  /**
   * Shows the result a cell keeps: its columns, then its rows as they are
   * read. Without effect on a result shown already, or folded.
   *
   * @param cell Cell.
   */
  function unfold(cell: NotebookCell): void {
    const result = of(cell.id)
    if (result.run === null || folded(cell) || result.tab?.id === result.run.id) {
      return
    }
    result.tab = runTab(result.run, cell.display?.grid ?? null)
    if (result.tab.awaitedRows !== null) {
      readings.set(cell.id, { run: result.run, tab: result.tab, page: 0 })
      void readRows()
    }
  }

  /**
   * Frees the rows of the result of a cell.
   *
   * @param cell Cell.
   */
  function fold(cell: NotebookCell): void {
    const result = results.get(cell.id)
    // A result not saved yet stays: it could not be read again.
    if (result?.tab && result.run?.id === result.tab.id) {
      readings.delete(cell.id)
      const rows = result.tab.result
      result.tab = null
      // The session of the cell still holds them.
      setTimeout(() => {
        if (rows) {
          rows.rows = markRaw([])
        }
      }, CLOSING_MS)
    }
  }

  /**
   * Number of readings of the runs asked: only the answer of the last one
   * counts.
   */
  let asked = 0

  /**
   * Reads the runs the server keeps, and gives each cell its state and its
   * result.
   */
  async function readRuns(): Promise<void> {
    const order = ++asked
    let runs: CellRun[]
    try {
      runs = await listRuns(notebookId)
    } catch (failure) {
      notify(errorMessage(failure), 'error')
      return
    }
    if (!scope.active || order !== asked) {
      return
    }
    for (const cell of cells()) {
      if (cell.kind !== 'sql') {
        continue
      }
      const own = runs.filter((run) => run.cell_id === cell.id)
      const last = own.at(-1)
      const kept = own.findLast(
        (run) => run.outcome === 'success' || (run.outcome === 'stopped' && run.columns.length > 0),
      )
      const result = of(cell.id)
      const former = result.run
      result.run = kept ?? null
      if (!busyHere(cell.id) && !result.refused) {
        result.state = last?.outcome ?? 'never'
        if (last?.outcome === 'error' && result.error === null) {
          result.error = last.error === null ? null : describe(last.error, last.text)
        }
      }
      if (kept === undefined) {
        // Deleted, or never written: a refused run keeps nothing.
        result.tab = former === null ? result.tab : null
      } else if (folded(cell)) {
        fold(cell)
      } else {
        unfold(cell)
      }
      const source = last?.on_notebook ? 'results' : (last?.connection_id ?? null)
      if (last?.outcome === 'running' && !busyHere(cell.id) && source !== null) {
        result.state = 'running'
        channelOf(source)
      }
    }
  }

  /**
   * Does a session of the page run a cell, or keep it waiting?
   *
   * @param cellId Id of the cell.
   */
  function busyHere(cellId: number): boolean {
    return (
      held.has(cellId) ||
      [...channels.values()].some(
        (channel) =>
          channel.current?.cell.id === cellId ||
          channel.queue.some((job) => job.cell.id === cellId),
      )
    )
  }

  // A cell folded frees its rows; unfolded, it reads them again.
  watch(
    () => cells().map((cell) => [cell, folded(cell)] as const),
    (now, before) => {
      for (const [cell, isFolded] of now) {
        const was = before.find(([other]) => other.id === cell.id)?.[1]
        if (was !== undefined && was !== isFolded) {
          if (isFolded) {
            fold(cell)
          } else {
            unfold(cell)
          }
        }
      }
    },
  )

  // A deleted cell leaves nothing.
  watch(
    () => cells().map((cell) => cell.id),
    (ids) => {
      for (const id of results.keys()) {
        if (!ids.includes(id)) {
          stop(id)
          results.delete(id)
          readings.delete(id)
          launched.delete(id)
        }
      }
    },
  )

  onScopeDispose(() => scope.stop())

  return {
    channels,
    of,
    shown,
    progressOf,
    progress,
    memory,
    largest,
    transactions,
    busy,
    run,
    runAll,
    stop,
    stopAll,
    catalog: catalogOfResults,
    readRuns,
  }
}

/**
 * Runs of a notebook, as its components receive them.
 */
export type NotebookRuns = ReturnType<typeof useNotebookRuns>
