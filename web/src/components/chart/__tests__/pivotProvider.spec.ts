import { readFile } from 'node:fs/promises'

import {
  type Bins,
  type ChartTable,
  dataProvider,
  type DataQuery,
  type Dimension,
  type Period,
  type Value,
} from 'abscisse'
import enginePath from 'virtual:pivot-engine-path'
import { beforeAll, describe, expect, it } from 'vitest'

import type { TypeFamily } from '@/api/generated/TypeFamily'
import type { Cell } from '@/api/querySession/state'
import { type PivotArea, PivotEngine } from '@/components/pivot/pivotEngine'

import { type ChartResult, pivotProvider, ROWS } from '../pivotProvider'

let module: WebAssembly.Module

beforeAll(async () => {
  module = await WebAssembly.compile(new Uint8Array(await readFile(enginePath)))
})

/**
 * Columns of the results of the tests.
 */
const FIELDS = ['at', 'day', 'country', 'size', 'amount']
const FAMILIES: TypeFamily[] = ['datetime', 'date', 'text', 'integer', 'decimal']

/**
 * Rows drawn at random, always the same: instants spread over some seconds, one in ten missing.
 *
 * @param count Number of rows.
 * @param start First instant.
 * @param seconds Time they cover.
 */
function draw(count: number, start: string, seconds: number): Cell[][] {
  let state = 42
  const random = () => {
    state = (Math.imul(state, 1_103_515_245) + 12_345) & 0x7fff_ffff
    return state / 0x8000_0000
  }
  const from = Date.parse(`${start}Z`)
  return Array.from({ length: count }, () => {
    const at = new Date(from + Math.floor(random() * seconds) * 1000).toISOString()
    const missing = random() < 0.1
    const country = ['France', 'Spain', 'Italy', null][Math.floor(random() * 4)] ?? null
    return [
      missing ? null : at.slice(0, 19).replace('T', ' '),
      missing ? null : at.slice(0, 10),
      country,
      String(Math.floor(random() * 4)),
      random() < 0.05 ? null : (random() * 100).toFixed(2),
    ]
  })
}

/**
 * Result held by an engine, as the panel holds it.
 *
 * @param rows Rows.
 */
async function resultOf(rows: Cell[][]): Promise<ChartResult> {
  const engine = await PivotEngine.create(module)
  engine.begin(FAMILIES)
  engine.append(rows, FAMILIES.length)
  engine.finish()
  return {
    names: FIELDS,
    types: FAMILIES.map((family) => ({ family, name: family })),
    rows: () => rows,
    raw: () => rows,
    engine: {
      async compute(request, order, layout, _targets, area) {
        const shape = engine.compute(request, order, layout)
        const { lines, columns } = area as PivotArea
        return {
          id: 1,
          shape,
          positions: [],
          lengths: { values: [], labels: [] } as never,
          durationMs: 0,
          received: rows.length,
          window: { firstLine: 0, firstColumn: 0, content: engine.window(lines, columns) },
        }
      },
    },
  }
}

/**
 * The same rows, as `dataProvider` reads them.
 *
 * @param rows Rows.
 */
function columnsOf(rows: Cell[][]): Record<string, Value[]> {
  return Object.fromEntries(
    FIELDS.map((field, index) => {
      const numeric = ['size', 'amount'].includes(field)
      const values = rows.map((row) => row[index] ?? null)
      return [field, numeric ? values.map((cell) => (cell === null ? null : Number(cell))) : values]
    }),
  )
}

/**
 * Lines of an answer, by their groups: whether each one holds a row, and its measures.
 *
 * @param table Answer.
 * @param groups Number of groups.
 */
function linesOf(table: ChartTable, groups: number): { key: string; figures: Value[] }[] {
  const absent = new Set(table.absent)
  const lines = table.columns[0]!.values.map((_, row) => {
    const values = table.columns.map((column) => column.values[row] ?? null)
    const key = JSON.stringify([absent.has(row), ...values.slice(0, groups)])
    return { key, figures: values.slice(groups) }
  })
  return lines.sort((a, b) => (a.key < b.key ? -1 : 1))
}

/**
 * Checks that two figures are the same. The average of the engine keeps six digits after the
 * point, that of the page those of a float.
 *
 * @param own Figure of the engine.
 * @param expected Figure of the page.
 */
function sameFigure(own: Value | undefined, expected: Value | undefined): boolean {
  return own === null || expected === null
    ? own === expected
    : Math.abs(Number(own) - Number(expected)) < 1e-5
}

/**
 * Differences between the answers of the two providers to a question, by the part that differs.
 *
 * @param rows Rows.
 * @param result The same rows, held by the engine.
 * @param groups Groups of the question.
 */
async function differences(
  rows: Cell[][],
  result: ChartResult,
  groups: Dimension[],
): Promise<string[]> {
  const query: DataQuery = {
    groups,
    measures: ['sum', 'avg', 'count', 'min', 'max'].map((compute) => ({
      field: 'amount',
      compute,
    })),
  }
  const { signal } = new AbortController()
  const own = await pivotProvider(result).read(query, signal)
  const expected = await dataProvider(columnsOf(rows)).read(query, signal)
  const lines = linesOf(own, groups.length)
  const others = linesOf(expected, groups.length)
  const same = (part: (table: ChartTable) => unknown) =>
    JSON.stringify(part(own)) === JSON.stringify(part(expected))
  const checks = {
    lines: lines.length === others.length && lines.every(({ key }, at) => key === others[at]!.key),
    figures: lines.every(({ figures }, line) =>
      figures.every((figure, index) => sameFigure(figure, others[line]?.figures[index])),
    ),
    columns: same(({ columns }) => columns.map(({ name, type }) => [name, type])),
    extent: same(({ extent }) => extent && [extent.from, extent.to]),
    classes: same(({ classes }) => classes?.map(({ from, to }) => [from, to]).toSorted()),
    notes: same(({ notes }) => notes?.map(({ code, count }) => [code, count])),
    order: same(({ columns }) => [...new Set(columns[0]!.values)]),
  }
  const wrong = Object.entries(checks).filter(([, right]) => !right)
  return wrong.map(([part]) => `${part}: ${JSON.stringify(groups)}`)
}

const PERIODS: Period[] = [
  'century',
  'decade',
  'year',
  'half',
  'quarter',
  'month',
  'week',
  'day',
  'hour',
  'minute',
  'second',
  'millisecond',
  'microsecond',
]

describe('pivotProvider', () => {
  const years = draw(300, '2023-11-20T00:00:00', 2 * 365 * 86_400)
  const hours = draw(100, '2026-03-01T22:58:00', 3 * 3600)
  const country: Dimension = { field: 'country' }

  it('answers as dataProvider does for every period, with and without series', async () => {
    for (const rows of [years, hours]) {
      const result = await resultOf(rows)
      for (const step of PERIODS) {
        expect(await differences(rows, result, [{ field: 'at', step }])).toEqual([])
        expect(await differences(rows, result, [{ field: 'at', step }, country])).toEqual([])
      }
    }
  }, 60_000)

  it('answers as dataProvider does for the free slices, their origin included', async () => {
    const long = await resultOf(years)
    for (const step of [
      { every: 5, unit: 'month' },
      { every: 2, unit: 'half', origin: '2023-03-01' },
      { every: 10, unit: 'day' },
      { every: 2, unit: 'week', origin: '2023-01-01' },
      { every: 24, unit: 'hour' },
      { every: 1, unit: 'day', origin: '2023-01-01 06:00:00' },
      { every: 5, unit: 'year' },
    ] as const) {
      expect(await differences(years, long, [{ field: 'at', step }, country])).toEqual([])
    }
    const short = await resultOf(hours)
    for (const step of [
      { every: 15, unit: 'minute' },
      { every: 7, unit: 'minute' },
      { every: 1, unit: 'hour', origin: '2026-01-01 00:30:00' },
      { every: 90, unit: 'second' },
      { every: 500, unit: 'millisecond' },
    ] as const) {
      expect(await differences(hours, short, [{ field: 'at', step }])).toEqual([])
    }
  }, 60_000)

  it('answers as dataProvider does for every part of a date', async () => {
    const result = await resultOf(years)
    for (const part of [
      'quarter',
      'month',
      'week',
      'monthday',
      'weekday',
      'hour',
      'minute',
      'second',
    ] as const) {
      expect(await differences(years, result, [{ field: 'at', part }, country])).toEqual([])
    }
  })

  it('answers as dataProvider does for the classes of numbers', async () => {
    const result = await resultOf(years)
    for (const bins of [
      {},
      { count: 7 },
      { count: 7, min: 10 },
      { count: 9, min: 10, max: 80 },
      { width: 0.1, empty: 'omit' },
      { width: 0.7, min: -3 },
      { width: 15, min: 0, max: 100 },
      { width: 15, max: 72.5 },
      { width: 15, min: 12.5, max: 80, empty: 'omit' },
    ] satisfies Bins[]) {
      expect(await differences(years, result, [{ field: 'amount', bins }])).toEqual([])
      expect(await differences(years, result, [{ field: 'amount', bins }, country])).toEqual([])
    }
    expect(await differences(years, result, [{ field: 'size', bins: { count: 20 } }])).toEqual([])
  })

  it('answers as dataProvider does for values, for dates as they are and for several groups', async () => {
    const result = await resultOf(years)
    for (const groups of [
      [country],
      [{ field: 'size' }, country],
      [{ field: 'day', type: 'date' }],
      [country, { field: 'day', step: 'year' }, { field: 'size' }],
      [
        { field: 'day', step: 'month' },
        { field: 'at', step: 'quarter' },
      ],
      [{ field: 'day', step: 'month', extent: { from: '2023-06-30', to: '2024-01-01' } }],
    ] satisfies Dimension[][]) {
      expect(await differences(years, result, groups)).toEqual([])
    }
  })

  it('gives the values of a group for a chart without a period nor an X', async () => {
    const result = await resultOf(years)
    const table = await pivotProvider(result).read(
      { groups: [], measures: [{ field: 'amount', compute: 'count' }] },
      new AbortController().signal,
    )
    const known = years.filter((row) => row[4] !== null).length
    expect(table.columns).toEqual([{ name: 'count(amount)', type: 'number', values: [known] }])
  })

  it('keeps the texts in the order of the rows, and counts the rows', async () => {
    const row = (country: string | null, size: string): Cell[] => [null, null, country, size, null]
    const rows = [row('Spain', '2'), row(null, '1'), row('France', '1'), row('Spain', '1')]
    const read = async (...fields: string[]) => {
      const groups = fields.map((field) => ({ field }))
      const measures = [{ field: ROWS, compute: 'count' }]
      const { signal } = new AbortController()
      const { columns } = await pivotProvider(await resultOf(rows)).read(
        { groups, measures },
        signal,
      )
      return columns.map(({ values }) => values)
    }
    expect(await read('country')).toEqual([
      ['Spain', null, 'France'],
      [2, 1, 1],
    ])
    expect(await read('size', 'country')).toEqual([
      [1, 1, 1, 2],
      ['Spain', null, 'France', 'Spain'],
      [1, 1, 1, 1],
    ])
  })

  it('draws the rows of the result as they are without a computation', async () => {
    const rows: Cell[][] = [
      ['2026-01-05 10:00:00', '2026-01-05', 'France', '1', '10.50'],
      ['2026-01-06 10:00:00', '2026-01-06', 'Spain', '2', null],
    ]
    const result = await resultOf(rows)
    const table = await pivotProvider(result).read(
      {
        groups: [{ field: 'day', type: 'date' }, { field: 'size' }],
        measures: [{ field: 'amount' }],
      },
      new AbortController().signal,
    )
    expect(table).toEqual({
      columns: [
        { name: 'day', type: 'date', values: ['2026-01-05', '2026-01-06'] },
        { name: 'size', type: 'number', values: [1, 2] },
        { name: 'amount', type: 'number', values: [10.5, null] },
      ],
      extent: { from: '2026-01-05', to: '2026-01-06' },
    })
  })

  it('names a column the result does not have, and a figure that is no number', async () => {
    const result = await resultOf(years)
    const read = (field: string) =>
      pivotProvider(result).read(
        { groups: [country], measures: [{ field, compute: 'min' }] },
        new AbortController().signal,
      )
    await expect(read('price')).rejects.toMatchObject({ detail: { code: 'column-unknown' } })
    await expect(read('country')).rejects.toMatchObject({ detail: { code: 'value-number' } })
  })
})
