// @vitest-environment node
import { readFileSync } from 'node:fs'

import enginePath from 'virtual:pivot-engine-path'
import { beforeAll, describe, expect, it } from 'vitest'

import { NO_OUTCOME, type Cell, type QueryResult } from '@/api/querySession/state'

import { BLOCK_ROWS, PivotClient, type PivotWorkerPort } from '../pivotClient'
import {
  type PivotAnswer,
  type PivotRequestLevel,
  type PivotRequestMessage,
  type WorkerState,
  FIRST_LAYOUT,
  LABEL_ORDER,
  PivotEngine,
  PivotError,
  answerMessage,
} from '../pivotEngine'

/**
 * Module of the engine, built by Vite before the tests.
 */
let module: WebAssembly.Module

beforeAll(async () => {
  module = await WebAssembly.compile(readFileSync(enginePath))
})

/**
 * Worker that runs the engine in the page, answering each message after the current task, as a
 * Worker would.
 */
class PageWorker implements PivotWorkerPort {
  onmessage: ((event: MessageEvent<PivotAnswer>) => void) | null = null
  /**
   * Messages received, by type.
   */
  readonly received: string[] = []
  /**
   * Has the Worker been stopped?
   */
  terminated = false
  /**
   * Messages handled so far: each waits for the previous one.
   */
  private queue: Promise<WorkerState>

  constructor() {
    this.queue = PivotEngine.create(module).then((engine) => ({
      engine,
      columns: 0,
      table: null,
    }))
  }

  postMessage(message: PivotRequestMessage): void {
    this.received.push(message.type)
    this.queue = this.queue.then((state) => {
      const answer = answerMessage(state, message)
      if (answer !== null && !this.terminated) {
        this.onmessage?.({ data: answer } as MessageEvent<PivotAnswer>)
      }
      return state
    })
  }

  terminate(): void {
    this.terminated = true
  }
}

/**
 * Received result, with its rows and the family of each column.
 *
 * @param rows Rows.
 * @param columns Names of the columns.
 * @param families Family of each column; none for a result saved before its columns were typed.
 */
function result(
  rows: Cell[][],
  columns: string[],
  families: QueryResult['columnTypes'] = [],
): QueryResult {
  return {
    sql: '',
    limit: 'added',
    expectedRows: null,
    executionUs: 0,
    executedAt: 0,
    columns,
    rightAligned: columns.map(() => false),
    columnTypes: families,
    rows,
    rowCount: rows.length,
    truncated: false,
    verb: 'other',
    outcome: NO_OUTCOME,
    elapsedMs: 0,
  }
}

/**
 * Level of the values of a column, as they are.
 *
 * @param column Index of the column.
 */
function level(column: number): PivotRequestLevel {
  return { column, precision: 'none' }
}

describe('PivotClient', () => {
  it('computes a table in a layout', async () => {
    const types = [{ family: 'text' as const, name: 'VARCHAR(10)' }]
    const client = new PivotClient(new PageWorker(), result([['a'], ['b']], ['x'], types))
    const request = {
      rows: [level(0)],
      columns: [],
      measures: [{ aggregate: 'count_star' as const, column: 0 }],
      filters: [],
    }
    const first = await client.compute(request)
    expect(first.shape.lines).toBe(3)
    expect(first.positions).toEqual([])
    expect(first.lengths).toEqual({ values: [1], labels: [0] })
    const table = await client.compute(
      request,
      LABEL_ORDER,
      { ...FIRST_LAYOUT, rows: { grandTotal: false, subtotals: [] } },
      [
        { path: [], measure: 0 },
        { path: [], measure: 1 },
      ],
    )
    expect(table.shape.lines).toBe(2)
    expect(table.positions).toEqual([0, null])
    expect(table.window).toBeNull()
  })

  it('computes a table with the window of the area drawn', async () => {
    const types = [{ family: 'text' as const, name: 'VARCHAR(10)' }]
    const client = new PivotClient(new PageWorker(), result([['a'], ['b']], ['x'], types))
    const request = {
      rows: [level(0)],
      columns: [],
      measures: [{ aggregate: 'count_star' as const, column: 0 }],
      filters: [],
    }
    const table = await client.compute(request, LABEL_ORDER, FIRST_LAYOUT, [], {
      lines: [1, 40],
      columns: [0, 4],
    })
    expect(table.window).toMatchObject({ firstLine: 1, firstColumn: 0 })
    expect(table.window?.content.lines.map((line) => line.label)).toEqual(['b', null])
    expect(table.window?.content.cells).toEqual([['1'], ['2']])
  })

  it('copies the rows in blocks, then computes and reads a table', async () => {
    const count = BLOCK_ROWS * 2 + 1
    const rows: Cell[][] = Array.from({ length: count }, (_, row) => [
      row % 2 === 0 ? 'pair' : 'impair',
      String(row),
    ])
    const types = [
      { family: 'text' as const, name: 'VARCHAR(10)' },
      { family: 'integer' as const, name: 'INT' },
    ]
    const worker = new PageWorker()
    const client = new PivotClient(worker, result(rows, ['parite', 'n'], types))
    await client.end()
    expect(worker.received).toEqual(['begin', 'rows', 'rows', 'rows', 'finish'])
    const table = await client.compute({
      rows: [level(0)],
      columns: [],
      measures: [{ aggregate: 'sum', column: 1 }],
      filters: [],
    })
    expect(table.shape).toMatchObject({ lines: 3, columns: 1, groups: 2, rows: count })
    expect(table.durationMs).toBeGreaterThanOrEqual(0)
    const window = await client.window(table.id, [0, 3], [0, 1])
    // Sum of the odd numbers below 40,001, of the even ones, of all.
    expect(window.lines.map((line) => line.label)).toEqual(['impair', 'pair', null])
    expect(window.cells).toEqual([['400000000'], ['400020000'], ['800020000']])
  })

  it('computes a table asked during the copy on all the rows', async () => {
    const rows: Cell[][] = Array.from({ length: BLOCK_ROWS * 3 }, () => ['a'])
    const client = new PivotClient(new PageWorker(), result(rows, ['x']))
    client.setKept(null)
    const table = await client.compute({
      rows: [],
      columns: [],
      measures: [{ aggregate: 'count_star', column: 0 }],
      filters: [],
    })
    expect(table.shape.rows).toBe(BLOCK_ROWS * 3)
  })

  it('follows the rows received after its start', async () => {
    const types = [
      { family: 'text' as const, name: 'VARCHAR(10)' },
      { family: 'integer' as const, name: 'INT' },
    ]
    const received = result([['b', '1']], ['x', 'n'], types)
    const worker = new PageWorker()
    const client = new PivotClient(worker, received)
    const request = {
      rows: [level(0)],
      columns: [],
      measures: [{ aggregate: 'sum' as const, column: 1 }],
      filters: [],
    }
    const first = await client.compute(request)
    expect(first.shape).toMatchObject({ groups: 1, rows: 1 })
    received.rows.push(['a', '2'], ['c', '3'], ['b', '4'])
    client.follow()
    const second = await client.compute(request)
    expect(second.shape).toMatchObject({ groups: 3, rows: 4 })
    // The new values take their place in the order of the grid.
    const window = await client.window(second.id, [0, 4], [0, 1])
    expect(window.lines.map((line) => line.label)).toEqual(['a', 'b', 'c', null])
    expect(window.cells).toEqual([['2'], ['5'], ['3'], ['10']])
    await client.end()
    client.follow()
    expect(worker.received).toEqual([
      'begin',
      'rows',
      'compute',
      'rows',
      'compute',
      'window',
      'finish',
    ])
    await expect(client.values(0)).resolves.toEqual(['a', 'b', 'c'])
  })

  it('keeps the rows of the filter of the grid among the rows received after it', async () => {
    const received = result([['a'], ['b']], ['x'])
    const client = new PivotClient(new PageWorker(), received)
    client.setKept((row) => row[0] === 'a')
    received.rows.push(['b'], ['a'], ['a'])
    client.follow()
    const table = await client.compute({
      rows: [],
      columns: [],
      measures: [{ aggregate: 'count_star', column: 0 }],
      filters: [],
    })
    expect(table.shape.rows).toBe(3)
    client.setKept(null)
    const all = await client.compute({
      rows: [],
      columns: [],
      measures: [{ aggregate: 'count_star', column: 0 }],
      filters: [],
    })
    expect(all.shape.rows).toBe(5)
  })

  it('refuses a window of a table replaced since', async () => {
    const client = new PivotClient(new PageWorker(), result([['a'], ['b']], ['x']))
    const first = await client.compute({ rows: [level(0)], columns: [], measures: [], filters: [] })
    const second = await client.compute({
      rows: [],
      columns: [level(0)],
      measures: [],
      filters: [],
    })
    await expect(client.window(first.id, [0, 1], [0, 1])).rejects.toEqual(
      new PivotError({ kind: 'stale' }),
    )
    expect((await client.window(second.id, [0, 1], [0, 3])).columns).toHaveLength(3)
  })

  it('takes the families missing from a saved result as other families', async () => {
    const client = new PivotClient(new PageWorker(), result([['1'], ['2']], ['n']))
    await client.end()
    await expect(
      client.compute({
        rows: [],
        columns: [],
        measures: [{ aggregate: 'sum', column: 0 }],
        filters: [],
      }),
    ).rejects.toEqual(new PivotError({ kind: 'not_numeric', measure: 0 }))
  })

  it('measures the rows kept by the filter of the grid', async () => {
    const client = new PivotClient(new PageWorker(), result([['a'], ['b'], ['a']], ['x']))
    await client.end()
    client.setKept((row) => row[0] === 'a')
    const table = await client.compute({
      rows: [level(0)],
      columns: [],
      measures: [{ aggregate: 'count_star', column: 0 }],
      filters: [],
    })
    expect(table.shape.rows).toBe(2)
  })

  it('reads the distinct values of a column, once the rows received are copied', async () => {
    const client = new PivotClient(new PageWorker(), result([['b'], [null], ['a']], ['x']))
    await expect(client.values(0)).resolves.toEqual([null, 'a', 'b'])
  })

  it('refuses the answers still awaited once closed', async () => {
    const worker = new PageWorker()
    const client = new PivotClient(worker, result([['a']], ['x']))
    await client.end()
    const computing = client.compute({ rows: [], columns: [], measures: [], filters: [] })
    client.close()
    expect(worker.terminated).toBe(true)
    await expect(computing).rejects.toThrowError('Pivot client closed')
    await expect(client.window(1, [0, 1], [0, 1])).rejects.toThrowError('Pivot client closed')
  })
})
