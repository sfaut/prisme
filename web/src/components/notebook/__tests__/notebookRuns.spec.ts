import { flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type EffectScope, effectScope, reactive } from 'vue'

import type { CellRun } from '@/api/generated/CellRun'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { ServerMessage } from '@/api/generated/ServerMessage'
import { FakeSocket, READY } from '@/api/__tests__/fakeSocket'
import type { Cell } from '@/api/querySession/state'

import { cellDisplay } from '@/stores/notebookCells'

import { type NotebookRuns, useNotebookRuns } from '../notebookRuns'

const api = vi.hoisted(() => ({
  listRuns: vi.fn<() => Promise<CellRun[]>>(),
  readRunRows: vi.fn<(id: number, run: number, page: number) => Promise<Cell[][]>>(),
  RUN_PAGE_ROWS: 2,
}))
vi.mock('@/api/notebooks', () => api)

/**
 * SQL cell on a connection.
 *
 * @param id Id of the cell.
 * @param connectionId Id of its connection.
 */
function sqlCell(id: number, connectionId = 1): NotebookCell {
  return {
    id,
    kind: 'sql',
    name: `cellule_${id}`,
    text: `SELECT ${id}`,
    source: { kind: 'connection', connection_id: connectionId, namespace: [] },
    display: null,
  }
}

/**
 * Run of a cell with one column, as the server keeps it.
 *
 * @param id Id of the run.
 * @param cellId Id of its cell.
 * @param change What differs from a success of three rows.
 */
function keptRun(id: number, cellId: number, change: Partial<CellRun> = {}): CellRun {
  return {
    id,
    cell_id: cellId,
    text: `SELECT ${cellId}`,
    connection_id: 1,
    on_notebook: false,
    namespace: [],
    chosen: [],
    reads: [],
    started_at: '2026-12-26T10:00:00Z',
    ended_at: '2026-12-26T10:00:01Z',
    outcome: 'success',
    error: null,
    report: { verb: 'select', outcome: { type: 'rows' } } as unknown as CellRun['report'],
    columns: [
      { name: 'n', type_info: { family: 'integer' } as never, right_aligned: true },
    ] as CellRun['columns'],
    row_count: 3,
    received_bytes: 30,
    execution_us: 1000,
    transfer_us: 1000,
    ...change,
  }
}

/**
 * Messages of the run of a cell, up to its rows.
 *
 * @param cell Cell run.
 * @param run Id of the run.
 */
function running(cell: NotebookCell, run: number): ServerMessage[] {
  return [
    {
      type: 'batch',
      cell: { id: cell.id },
      queries: [{ query: 0, tab: run, ordinal: 1, sql: cell.text, start: 0, end: 8 }],
    } as unknown as ServerMessage,
    { type: 'started', query: 0 },
    {
      type: 'columns',
      query: 0,
      columns: ['n'],
      right_aligned: [true],
      types: [{ family: 'integer' }],
      sql: cell.text,
      limit: 'not_applicable',
      expected_rows: null,
      execution_us: 1000,
      executed_at: 0,
    } as unknown as ServerMessage,
    { type: 'rows', query: 0, rows: [['1']] },
  ]
}

/**
 * Messages of the end of a successful run.
 */
const ENDED = [
  {
    type: 'done',
    query: 0,
    row_count: 1,
    truncated: false,
    verb: 'select',
    outcome: { type: 'rows' },
    elapsed_ms: 1,
    namespace: [],
  },
  { type: 'batch_done' },
] as unknown as ServerMessage[]

/**
 * Failure of a run.
 */
const FAILED = [
  {
    type: 'error',
    query: 0,
    message: '',
    detail: { code: 'engine', engine: 'mariadb', message: 'no table' },
  },
  { type: 'batch_done' },
] as unknown as ServerMessage[]

let scope: EffectScope

/**
 * Runs of a notebook with the given cells.
 *
 * @param cells Cells of the notebook.
 */
function runsOf(cells: NotebookCell[]): NotebookRuns {
  scope = effectScope()
  return scope.run(() =>
    useNotebookRuns(
      7,
      () => cells,
      () => null,
    ),
  )!
}

/**
 * Delivers messages on a session, and lets the page apply them.
 *
 * @param socket Session.
 * @param messages Messages of the server.
 */
async function deliver(socket: FakeSocket, messages: ServerMessage[]): Promise<void> {
  for (const message of messages) {
    socket.emit('message', message)
  }
  await vi.advanceTimersByTimeAsync(100)
  await flushPromises()
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.useFakeTimers()
  vi.stubGlobal('WebSocket', FakeSocket)
  FakeSocket.opened = []
  api.listRuns.mockReset().mockResolvedValue([])
  api.readRunRows.mockReset().mockResolvedValue([])
})

afterEach(() => {
  scope.stop()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('useNotebookRuns', () => {
  it('runs the cells of a connection one after the other, on one session', async () => {
    const cells = [sqlCell(1), sqlCell(2), sqlCell(3, 9)]
    const runs = runsOf(cells)
    const ends = cells.map((cell) => runs.run(cell))
    await flushPromises()
    expect(FakeSocket.opened.map(({ url }) => new URL(url).pathname)).toEqual([
      '/api/notebooks/7/sessions/1',
      '/api/notebooks/7/sessions/9',
    ])
    const socket = FakeSocket.opened[0]!
    await deliver(socket, [READY])
    expect(socket.sent).toMatchObject([{ type: 'run', cell: 1, sql: 'SELECT 1' }])
    expect([1, 2].map((id) => runs.of(id).state)).toEqual(['running', 'waiting'])

    await deliver(socket, running(cells[0]!, 41))
    expect(runs.shown(1)?.result?.rows).toEqual([['1']])
    api.listRuns.mockResolvedValue([keptRun(41, 1, { row_count: 1 })])
    await deliver(socket, ENDED)
    expect(await ends[0]).toBe('success')
    expect(runs.of(1).tab?.id).toBe(41)
    // The rows received stay: nothing is read again.
    expect(api.readRunRows).not.toHaveBeenCalled()
    expect(socket.sent).toHaveLength(2)
    expect(socket.sent[1]).toMatchObject({ cell: 2 })
  })

  it('keeps the former result under the error of a failed run', async () => {
    const cell = sqlCell(1)
    const runs = runsOf([cell])
    api.listRuns.mockResolvedValue([keptRun(40, 1)])
    api.readRunRows.mockResolvedValueOnce([['1'], ['2']]).mockResolvedValueOnce([['3']])
    await runs.readRuns()
    await flushPromises()
    expect(api.readRunRows.mock.calls).toEqual([
      [7, 40, 0],
      [7, 40, 1],
    ])
    expect(runs.shown(1)?.result?.rows).toEqual([['1'], ['2'], ['3']])

    const end = runs.run(cell)
    await flushPromises()
    await deliver(FakeSocket.opened[0]!, [READY])
    await deliver(FakeSocket.opened[0]!, running(cell, 41).slice(0, 2))
    expect(runs.shown(1)?.id).toBe(40)
    api.listRuns.mockResolvedValue([keptRun(40, 1), keptRun(41, 1, { outcome: 'error' })])
    await deliver(FakeSocket.opened[0]!, FAILED)
    expect(await end).toBe('error')
    expect(runs.of(1).error).not.toBeNull()
    expect(runs.shown(1)?.id).toBe(40)
  })

  it('frees the rows of a folded result, and reads them again once unfolded', async () => {
    const cell = reactive(sqlCell(1))
    const runs = runsOf([cell])
    api.listRuns.mockResolvedValue([keptRun(40, 1, { row_count: 1 })])
    api.readRunRows.mockResolvedValue([['1']])
    cell.display = { ...cellDisplay(cell), view: 'code' }
    await runs.readRuns()
    expect(api.readRunRows).not.toHaveBeenCalled()
    expect(runs.of(1).run?.row_count).toBe(1)
    cell.display!.view = 'both'
    await flushPromises()
    expect(runs.shown(1)?.result?.rows).toEqual([['1']])
    expect(runs.memory.value).toBeGreaterThan(0)
    cell.display!.folded = true
    await flushPromises()
    expect(runs.shown(1)).toBeNull()
    expect(FakeSocket.opened).toHaveLength(0)
  })

  it('reads the rows of a folded result that a chart draws', async () => {
    const cell = reactive(sqlCell(1))
    cell.display = { ...cellDisplay(cell), folded: true }
    const chart = reactive<NotebookCell>({
      ...sqlCell(2),
      kind: 'chart',
      text: cell.name.toUpperCase(),
      source: null,
    })
    const runs = runsOf([cell, chart])
    api.listRuns.mockResolvedValue([keptRun(40, 1, { row_count: 1 })])
    api.readRunRows.mockResolvedValue([['1']])
    await runs.readRuns()
    await flushPromises()
    expect(runs.shown(1)?.result?.rows).toEqual([['1']])
    chart.display = { ...cellDisplay(chart), folded: true }
    await flushPromises()
    expect(runs.shown(1)).toBeNull()
  })

  it('fails the cells that wait when their source is out of reach', async () => {
    const cells = [sqlCell(1), sqlCell(2)]
    const runs = runsOf(cells)
    const ends = cells.map((cell) => runs.run(cell))
    await flushPromises()
    const socket = FakeSocket.opened[0]!
    socket.emit('message', {
      type: 'error',
      query: null,
      message: '',
      detail: { code: 'no_connection' },
    })
    socket.emit('close')
    await flushPromises()
    expect(await Promise.all(ends)).toEqual(['error', 'error'])
    // The server has no trace of them: their error stays all the same.
    await runs.readRuns()
    expect(runs.of(2)).toMatchObject({ state: 'error', refused: true })
  })

  it('forgets a cell stopped while it waits', async () => {
    const cells = [sqlCell(1), sqlCell(2)]
    const runs = runsOf(cells)
    void runs.run(cells[0]!)
    const second = runs.run(cells[1]!)
    runs.stop(2)
    expect(await second).toBe('never')
    await flushPromises()
    await deliver(FakeSocket.opened[0]!, [READY])
    expect(FakeSocket.opened[0]!.sent).toHaveLength(1)
  })

  it('takes back the run that goes on after a reload', async () => {
    const cell = sqlCell(1)
    const runs = runsOf([cell])
    api.listRuns.mockResolvedValue([
      keptRun(41, 1, { outcome: 'running', columns: [], row_count: 0 }),
    ])
    await runs.readRuns()
    await flushPromises()
    expect(FakeSocket.opened).toHaveLength(1)
    await deliver(FakeSocket.opened[0]!, [READY])
    expect(runs.of(1).state).toBe('running')
  })

  it('runs the cells of the notebook after those they read', async () => {
    const [a, b, c] = [sqlCell(1, 1), sqlCell(2, 2), sqlCell(3)]
    c.source = { kind: 'notebook' }
    api.listRuns.mockResolvedValue([keptRun(10, 1), keptRun(11, 2), keptRun(12, 3)])
    const runs = runsOf([a, b, c])
    runs.runAll([a, b, c], (id) => (id === 3 ? [a, b] : []))
    await flushPromises()
    const [first, second] = FakeSocket.opened as [FakeSocket, FakeSocket]
    await deliver(first, [READY])
    await deliver(first, [...running(a, 10), ...ENDED])
    expect(FakeSocket.opened).toHaveLength(2)
    expect(runs.of(3).state).toBe('waiting')
    await deliver(second, [READY])
    await deliver(second, [...running(b, 11), ...ENDED])
    await flushPromises()
    const third = FakeSocket.opened[2]!
    expect(third.url).toContain('/api/notebooks/7/sessions/results')
    await deliver(third, [READY])
    await deliver(third, [...running(c, 12), ...ENDED])
    expect([1, 2, 3].map((id) => runs.of(id).state)).toEqual(['success', 'success', 'success'])
  })

  it('does not run a cell that reads one that failed, and stops those that wait', async () => {
    const [a, b] = [sqlCell(1), sqlCell(2)]
    b.source = { kind: 'notebook' }
    const runs = runsOf([a, b])
    runs.runAll([a, b], (id) => (id === 2 ? [a] : []))
    await flushPromises()
    await deliver(FakeSocket.opened[0]!, [READY])
    await deliver(FakeSocket.opened[0]!, [running(a, 10)[0]!, ...FAILED])
    await flushPromises()
    expect(runs.of(2).state).toBe('error')
    expect(runs.of(2).error?.text).toContain('cellule_1')
    expect(FakeSocket.opened).toHaveLength(1)

    runs.runAll([a, b], (id) => (id === 2 ? [a] : []))
    runs.stopAll()
    await flushPromises()
    expect(runs.of(2).state).toBe('never')
  })
})
