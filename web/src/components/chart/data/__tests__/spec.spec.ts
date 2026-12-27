import { describe, expect, it } from 'vitest'

import { ROWS } from '../../pivotSource'
import type { ChartKind } from '../../settings/kinds'
import type { ChartValues } from '../../settings/values'
import { dataChoices } from '../choices'
import { type Field, NONE } from '../fields'
import { DateExtent, groupingsFor } from '../grouping'
import { drawnReferences } from '../references'
import { chartSpec } from '../spec'

const FIELDS: Field[] = [
  { name: 'day', family: 'date' },
  { name: 'country', family: 'text' },
  { name: 'amount', family: 'decimal' },
]

/**
 * What Abscisse draws for some values.
 *
 * @param kind Kind.
 * @param values Values changed.
 * @param fields Columns.
 */
function draw(kind: ChartKind, values: ChartValues = {}, fields = FIELDS) {
  return chartSpec(kind, dataChoices(kind, fields, values), fields, values, 'month', 'Rows')
}

const DAY = { field: 'day', label: 'day' }
const COUNTRY = { field: 'country', label: 'country' }
const AMOUNT = { field: 'amount', compute: 'sum', label: 'amount' }

describe('chartSpec', () => {
  it('draws the proposals of each kind', () => {
    expect(draw('line')).toEqual({ kind: 'line', x: { ...DAY, period: 'month' }, y: [AMOUNT] })
    expect(draw('bar')).toMatchObject({ kind: 'bar', direction: 'vertical' })
    expect(draw('donut')).toEqual({ kind: 'pie', x: COUNTRY, y: [AMOUNT] })
    expect(draw('ranking')).toEqual({
      kind: 'ranking',
      y: [AMOUNT],
      series: COUNTRY,
      best: 'highest',
    })
    expect(draw('radar', { stack: 'share' })).toEqual({ kind: 'radar', x: COUNTRY, y: [AMOUNT] })
    expect(draw('funnel', { sort: 'value', direction: 'horizontal' })).toMatchObject({
      kind: 'funnel',
      direction: 'horizontal',
      x: COUNTRY,
      sort: 'value',
    })
    expect(draw('histogram')).toEqual({
      kind: 'histogram',
      x: { field: 'amount', label: 'amount', bins: {} },
      y: [{ field: ROWS, compute: 'count', label: 'Rows' }],
    })
  })

  it('draws the kinds made of another one', () => {
    expect(draw('gauge')).toEqual({ kind: 'gauge', y: [AMOUNT] })
    expect(draw('radial', { sort: 'value' })).toEqual({
      kind: 'gauge',
      x: COUNTRY,
      y: [AMOUNT],
      sort: 'value',
    })
    expect(draw('waffle', { x: 'day', series: 'country' })).toEqual({
      kind: 'unit',
      x: { ...DAY, period: 'month' },
      y: [AMOUNT],
      series: COUNTRY,
    })
    expect(draw('heatmap')).toMatchObject({ kind: 'heatmap', x: DAY, series: COUNTRY })
    expect(draw('calendar')).toEqual({ kind: 'heatmap', x: { ...DAY, period: 'day' }, y: [AMOUNT] })
    expect(draw('calendar', {}, FIELDS.slice(1, 2))).toBeNull()
  })

  it('draws nothing without the column that a kind needs', () => {
    const names = FIELDS.slice(1, 2)
    expect(draw('histogram', {}, names)).toBeNull()
    expect(draw('sankey', {}, names)).toBeNull()
  })

  it('groups the dates as chosen', () => {
    expect(draw('line', { grouping: 'week', every: 2 })?.x).toMatchObject({
      period: { every: 2, unit: 'week' },
    })
    expect(draw('line', { grouping: 'none' })?.x).toEqual({ ...DAY, type: 'date' })
    expect(draw('line', { grouping: 'part:month' })).toMatchObject({
      x: { part: 'month' },
      series: { field: 'day', period: 'year' },
    })
  })

  it('draws the values as they are, the count of the rows left out', () => {
    expect(draw('line', { compute: NONE, y: [ROWS, 'amount'] })).toMatchObject({
      x: { ...DAY, type: 'date' },
      y: [{ field: 'amount', label: 'amount' }],
    })
  })

  it('orders and stacks as chosen, an order made by hand first', () => {
    const values = { sort: 'value', stack: 'share', seriesOrder: ['b', 'a'], 'bins.width': 5 }
    expect(draw('bar', values)).toMatchObject({ sort: 'value', stack: 'share' })
    expect(draw('pie', values)).toMatchObject({ sort: 'data', seriesOrder: ['b', 'a'] })
    expect(draw('histogram', values)?.x?.bins).toEqual({ width: 5 })
  })
})

describe('DateExtent', () => {
  it('proposes a period after the time covered', () => {
    const cases = [
      ['2026-01-01 10:00:00', '2026-01-01 10:20:00', 'minute'],
      ['2026-01-01', '2026-01-02', 'hour'],
      ['2026-01-01', '2026-03-01', 'day'],
      ['2024-01-01', '2026-01-01', 'month'],
      ['2018-01-01', '2026-01-01', 'quarter'],
      ['1950-01-01', '2026-01-01', 'year'],
    ] as const
    for (const [first, last, period] of cases) {
      expect(new DateExtent([[last], [null], [first]], 0).period(true)).toBe(period)
    }
    expect(new DateExtent([['2026-01-01'], ['2026-01-02']], 0).period(false)).toBe('day')
    expect(new DateExtent([[null], ['infinity']], 0).period(true)).toBe('month')
  })

  it('goes on with the rows received since', () => {
    const rows = [['2026-01-01']]
    const extent = new DateExtent(rows, 0)
    expect(extent.period(false)).toBe('day')
    rows.push(['1926-01-01'])
    expect(extent.period(false)).toBe('year')
  })

  it('offers the hours for the dates with a time alone', () => {
    expect(groupingsFor(false)).not.toContain('hour')
    expect(groupingsFor(true)).toEqual(expect.arrayContaining(['hour', 'part:hour']))
  })
})

describe('drawnReferences', () => {
  it('draws the lines whose value is typed', () => {
    const line = (axis: 'x' | 'y', at: string) => ({ axis, at, label: '', color: '' })
    const at = (typed: string, x: 'number' | 'date' | 'text', axis: 'x' | 'y' = 'x') =>
      drawnReferences([line(axis, typed)], x).map((one) => one.at)
    expect(at('4 500,5', 'date', 'y')).toEqual([4500.5])
    expect(at('', 'date', 'y')).toEqual([])
    expect(at('2026-0', 'date')).toEqual([])
    expect(at('2026-05', 'date')).toEqual(['2026-05'])
    expect(at('France', 'text')).toEqual(['France'])
    expect(at('12', 'number')).toEqual([12])
  })
})
