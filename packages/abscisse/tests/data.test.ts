import { describe, expect, it } from 'vitest'

import type { Columns, DataQuery, Rows } from '../src/contracts/data'
import { dataSource, tableFromRows } from '../src/index'
import { freeze, sales } from './helpers'

const { signal } = new AbortController()
const ask = (data: Rows | Columns, query: DataQuery) => dataSource(data).read(freeze(query), signal)
const values = async (data: Rows | Columns, query: DataQuery) =>
  (await ask(data, query)).columns.map((column) => column.values)

const sum = [{ field: 'amount', compute: 'sum' }]

describe('dataProvider', () => {
  it('adds the sales up by month and by country', async () => {
    const table = await ask(sales, {
      groups: [{ field: 'sold_at', period: 'month' }, { field: 'country' }],
      measures: sum,
    })
    expect(table).toEqual({
      columns: [
        { name: 'sold_at', type: 'date', values: ['2026-01', '2026-01', '2026-02', '2026-02'] },
        { name: 'country', type: 'text', values: ['France', 'Belgique', 'France', 'Belgique'] },
        { name: 'sum(amount)', type: 'number', values: [160, 105, 145, 90] },
      ],
      extent: { from: '2026-01-04', to: '2026-02-24' },
    })
  })

  it('groups by any column, in the order of the data', async () => {
    const query = { groups: [{ field: 'shelf' }, { field: 'country' }], measures: sum }
    expect(await values(sales, query)).toEqual([
      ['Livres', 'Livres', 'Jeux', 'Jeux'],
      ['France', 'Belgique', 'France', 'Belgique'],
      [175, 135, 130, 60],
    ])
  })

  it('gives the same from rows and from columns', async () => {
    const columns: Columns = {
      country: sales.map((row) => row.country ?? null),
      amount: sales.map((row) => row.amount ?? null),
    }
    const query = {
      groups: [{ field: 'country' }],
      measures: [
        { field: 'amount', compute: 'sum', label: 'Total' },
        { field: 'amount', compute: 'avg' },
        { field: 'amount', compute: 'min' },
        { field: 'amount', compute: 'max' },
        { field: 'country', compute: 'count' },
      ],
    }
    const table = await ask(freeze(columns), query)
    expect(table).toEqual(await ask(sales, query))
    expect(table.columns.map((column) => column.values)).toEqual([
      ['France', 'Belgique'],
      [305, 195],
      [305 / 7, 32.5],
      [25, 15],
      [70, 55],
      [7, 6],
    ])
  })

  it('takes values already computed as they are, in the order of the data', async () => {
    const rows = [
      { month: '2026-02', amount: 7 },
      { month: '2026-01', amount: null },
    ]
    const query: DataQuery = {
      groups: [{ field: 'month', type: 'date' }],
      measures: [{ field: 'amount' }],
    }
    expect(await ask(rows, query)).toEqual({
      columns: [
        { name: 'month', type: 'date', values: ['2026-02', '2026-01'] },
        { name: 'amount', type: 'number', values: [7, null] },
      ],
      extent: { from: '2026-01', to: '2026-02' },
    })
  })

  it('adds the periods without data, and tells them', async () => {
    const rows = [
      { sold_at: '2026-01-04', amount: 40 },
      { sold_at: '2026-03-09', amount: 55 },
    ]
    const groups: DataQuery['groups'] = [{ field: 'sold_at', period: 'month' }]
    const table = await ask(rows, {
      groups,
      measures: [...sum, { field: 'amount', compute: 'avg' }],
    })
    expect(table.columns.map((column) => column.values)).toEqual([
      ['2026-01', '2026-02', '2026-03'],
      [40, 0, 55],
      [40, null, 55],
    ])
    expect(table.empty).toEqual([1])
  })

  it('adds the periods that one series alone lacks', async () => {
    const rows = [
      { at: '2026-01', who: 'a', amount: 1 },
      { at: '2026-02', who: 'b', amount: 2 },
    ]
    const table = await ask(rows, {
      groups: [{ field: 'at', period: 'month' }, { field: 'who' }],
      measures: sum,
    })
    expect(table.columns[2]?.values).toEqual([1, 0, 0, 2])
    expect(table.empty).toEqual([1, 2])
  })

  it('covers the bounds given', async () => {
    const table = await ask([{ at: '2026-02-10', amount: 1 }], {
      groups: [{ field: 'at', period: 'month', extent: { from: '2026-01-12', to: '2026-03-20' } }],
      measures: sum,
    })
    expect(table.columns[0]?.values).toEqual(['2026-01', '2026-02', '2026-03'])
    expect(table.extent).toEqual({ from: '2026-01-12', to: '2026-03-20' })
  })

  it('puts every value of a part, all years together', async () => {
    const rows = [
      { at: '2024-03-01', amount: 1 },
      { at: '2026-03-31', amount: 2 },
    ]
    const groups: DataQuery['groups'] = [{ field: 'at', part: 'month' }]
    const table = await ask(rows, { groups, measures: sum })
    expect(table.columns[0]).toMatchObject({ type: 'number' })
    expect(table.columns[0]?.values).toHaveLength(12)
    expect(table.columns[1]?.values[2]).toBe(3)
    expect(table.empty).toHaveLength(11)
  })

  it('counts the rows without a date rather than drop them in silence', async () => {
    const table = await ask(
      [
        { at: null, amount: 1 },
        { at: '2026-01-01', amount: 2 },
      ],
      {
        groups: [{ field: 'at', period: 'year' }],
        measures: sum,
      },
    )
    expect(table.columns[1]?.values).toEqual([2])
    expect(table.notes).toEqual([{ code: 'date-missing', count: 1 }])
  })

  it('tells that the periods are too many to be added', async () => {
    const table = await ask(
      [
        { at: '2020-01-01', amount: 1 },
        { at: '2026-01-01', amount: 2 },
      ],
      {
        groups: [{ field: 'at', period: 'second' }],
        measures: sum,
      },
    )
    expect(table.columns[1]?.values).toEqual([1, 2])
    expect(table.notes).toEqual([{ code: 'periods-not-filled', count: 1 }])
  })

  it('puts numbers and dates in order, a missing value last', async () => {
    const rows = [10, null, 9].map((size) => ({ size, amount: 1 }))
    expect((await values(rows, { groups: [{ field: 'size' }], measures: sum }))[0]).toEqual([
      9,
      10,
      null,
    ])
  })

  it('leaves the missing values out of a computation, as SQL does', async () => {
    const rows = [
      { k: 'a', amount: null },
      { k: 'a', amount: 4 },
      { k: 'b', amount: null },
    ]
    const measures = ['sum', 'avg', 'count', 'min'].map((compute) => ({ field: 'amount', compute }))
    expect(await values(rows, { groups: [{ field: 'k' }], measures })).toEqual([
      ['a', 'b'],
      [4, null],
      [4, null],
      [1, 0],
      [4, null],
    ])
  })

  it('reads a decimal written as a text', async () => {
    const rows = [{ k: 'a', amount: '12.50' }]
    expect(await values(rows, { groups: [{ field: 'k' }], measures: sum })).toEqual([['a'], [12.5]])
  })

  it('answers without a row for empty data', async () => {
    const query: DataQuery = { groups: [{ field: 'at', period: 'month' }], measures: sum }
    expect(await values([], query)).toEqual([[], []])
    expect(await values({ at: [], amount: [] }, query)).toEqual([[], []])
  })

  it('groups 200,000 rows in a moment', async () => {
    const rows = Array.from({ length: 200_000 }, (_, row) => ({
      at: `20${10 + (row % 15)}-0${(row % 9) + 1}-1${row % 10}`,
      who: `s${row % 8}`,
      amount: row % 100,
    }))
    const start = performance.now()
    const table = await ask(rows, {
      groups: [{ field: 'at', period: 'month' }, { field: 'who' }],
      measures: sum,
    })
    expect(performance.now() - start).toBeLessThan(2000)
    const total = table.columns[2]?.values.reduce<number>((all, one) => all + Number(one), 0)
    expect(total).toBe(rows.reduce((all, { amount }) => all + amount, 0))
  })
})

describe('errors of the data', () => {
  const raw: DataQuery = { groups: [{ field: 'month' }], measures: [{ field: 'amount' }] }
  it.each<[unknown, string]>([
    [
      null,
      'the data is null: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
    ],
    [
      [['2026-01', 7069]],
      'row 0 is a list, without names of columns: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
    ],
    [
      { month: '2026-01', amount: 7069 },
      '"month" holds "2026-01", not a list of values: give a list of rows, [{ month: "2026-01" }], or an object of columns, { month: ["2026-01"] }',
    ],
    [{ month: ['a', 'b'], amount: [1] }, 'columns of different lengths: month 2, amount 1'],
    [[{ month: 'a', amout: 1 }], 'no column "amount": the rows have month, amout'],
    [[{ month: 'a', amount: 'x' }], '"amount" holds "x" in row 0, not a number'],
    [
      [{ month: 'a', amount: true }],
      '"amount" holds true in row 0: a value is a number, a text or null',
    ],
  ])('%j', async (data, message) => {
    await expect(ask(data as Rows, raw)).rejects.toThrow(message)
  })

  it('names a date that does not exist', async () => {
    const query: DataQuery = { groups: [{ field: 'at', period: 'month' }], measures: sum }
    await expect(ask([{ at: '2026-02-30', amount: 1 }], query)).rejects.toThrow(
      '"at" holds "2026-02-30" in row 0, not a date',
    )
  })
})

describe('tableFromRows', () => {
  const query: DataQuery = {
    groups: [{ field: 'sold_at', period: 'month' }, { field: 'country' }],
    measures: sum,
  }

  it('turns the rows of a server into columns, in the order of the question', () => {
    const rows = [{ amount: '160', country: 'France', sold_at: '2026-01' }]
    expect(tableFromRows(rows, query)).toEqual({
      columns: [
        { name: 'sold_at', type: 'date', values: ['2026-01'] },
        { name: 'country', type: 'text', values: ['France'] },
        { name: 'sum(amount)', type: 'number', values: [160] },
      ],
    })
  })

  it('refuses two measures of one column', () => {
    const twice = { ...query, measures: [...sum, { field: 'amount', compute: 'avg' }] }
    expect(() => tableFromRows([], twice)).toThrow('two measures of "amount"')
  })
})
