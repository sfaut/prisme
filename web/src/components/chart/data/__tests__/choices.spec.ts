import { describe, expect, it } from 'vitest'

import type { TypeFamily } from '@/api/generated/TypeFamily'

import { ROWS } from '../../pivotProvider'
import type { ChartKind } from '../../settings/kinds'
import type { ChartValues } from '../../settings/values'
import { dataChoices } from '../choices'
import { type Field, fieldsOf, isFigure, NONE, YEARS } from '../fields'

/**
 * Columns of the tests.
 *
 * @param columns Name and family of each one.
 */
function fields(columns: Record<string, TypeFamily>): Field[] {
  return Object.entries(columns).map(([name, family]) => ({ name, family }))
}

const SALES = fields({
  id: 'integer',
  day: 'date',
  country: 'text',
  family: 'text',
  amount: 'decimal',
  quantity: 'integer',
})

/**
 * What a chart draws of the sales.
 *
 * @param kind Kind.
 * @param values Values changed.
 */
const sales = (kind: ChartKind, values: ChartValues = {}) => dataChoices(kind, SALES, values)

describe('fieldsOf', () => {
  it('tells apart the columns of one name, and those named as a choice', () => {
    const types = [{ name: 'int', family: 'integer' as const }]
    expect(fieldsOf(['id', 'id', '*', '', '*none'], types)).toEqual([
      { name: 'id', family: 'integer' },
      { name: 'id (2)', family: 'other' },
      { name: '* (2)', family: 'other' },
      { name: '(2)', family: 'other' },
      { name: '*none (2)', family: 'other' },
    ])
  })

  it('takes neither the years nor the identifiers for figures', () => {
    const columns = fields({ id: 'integer', customer_id: 'integer', year: 'year', paid: 'integer' })
    expect(columns.filter(isFigure).map(({ name }) => name)).toEqual(['paid'])
  })
})

describe('dataChoices', () => {
  it('proposes the columns of each kind after their types', () => {
    expect(sales('bars')).toMatchObject({ x: 'day', y: ['amount'], series: NONE, compute: 'sum' })
    expect(sales('pie')).toMatchObject({ x: 'country', y: ['amount'], levels: [] })
    expect(sales('histogram')).toMatchObject({ x: 'amount', y: [ROWS] })
    expect(sales('flows')).toMatchObject({ x: 'country', series: 'family', y: ['amount'] })
    expect(sales('ranks')).toMatchObject({ x: 'country', along: NONE, grouping: 'none' })
  })

  it('proposes the figures of a gauge, the rows of a heatmap and the days of a calendar', () => {
    expect(sales('gauge', { x: 'day', series: 'country' })).toMatchObject({
      x: null,
      y: ['amount'],
      series: NONE,
      grouping: 'none',
    })
    expect(sales('radial')).toMatchObject({ x: 'country', series: NONE })
    expect(sales('units', { series: 'family' })).toMatchObject({ x: 'country', series: 'family' })
    expect(sales('heatmap')).toMatchObject({ x: 'day', series: 'country' })
    expect(sales('heatmap', { series: NONE }).series).toBe(NONE)
    expect(sales('heatmap', { grouping: 'part:month' }).series).toBe(YEARS)
    expect(sales('calendar', { x: 'country', series: 'country' })).toMatchObject({
      x: 'day',
      series: NONE,
      grouping: 'none',
    })
    expect(dataChoices('calendar', fields({ country: 'text' }), {}).x).toBeNull()
  })

  it('counts the rows of a result without a figure', () => {
    const names = fields({ country: 'text', city: 'text' })
    expect(dataChoices('bars', names, {})).toMatchObject({ x: 'country', y: [ROWS] })
    expect(dataChoices('histogram', names, {}).x).toBeNull()
    expect(dataChoices('flows', fields({ country: 'text' }), {}).series).toBe(NONE)
  })

  it('keeps the choices that the result and the kind still have', () => {
    const values = { x: 'country', y: ['quantity', 'gone', 'amount'], series: 'family' }
    expect(sales('bars', values)).toMatchObject({ x: 'country', series: 'family' })
    expect(sales('bars', values).y).toEqual(['quantity', 'amount'])
    expect(sales('pie', values)).toMatchObject({ y: ['quantity'], series: NONE })
    expect(sales('histogram', values).x).toBe('amount')
    expect(sales('bars', { x: 'gone', y: ['gone'] })).toEqual(sales('bars'))
  })

  it('keeps the years apart when the dates are grouped all years together', () => {
    const grouping = 'part:month'
    expect(sales('lines', { grouping }).series).toBe(YEARS)
    expect(sales('lines', { grouping, series: NONE }).series).toBe(NONE)
    expect(sales('lines', { grouping, series: 'country' }).series).toBe('country')
    expect(sales('pie', { x: 'day', grouping }).series).toBe(NONE)
  })

  it('groups no dates without a computation', () => {
    expect(sales('lines', { compute: NONE, grouping: 'month' }).grouping).toBe('none')
  })
})
