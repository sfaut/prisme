/**
 * Places of the values of X. Numbers and dates stand where their value says, in order, so that a
 * gap in the data shows as a gap; texts stand side by side, at equal distances.
 */

import type { ChartColumn, NumberClass, Value } from '../contracts/data'
import type { Period } from '../contracts/spec'
import { microsOf } from '../dates/coverage'
import { dateOf, type Instant } from '../dates/instant'
import { finer, readName } from '../dates/names'
import { PERIODS } from '../dates/slices'
import { ChartError, nameOf } from '../messages'

/**
 * How the values of X stand along their axis.
 */
export type Placing =
  | { kind: 'texts' }
  | { kind: 'numbers'; at: number[] }
  | { kind: 'classes'; classes: NumberClass[] }
  | {
      kind: 'dates'
      at: number[]

      /**
       * The finest unit the dates are written to.
       */
      unit: Period
    }

/**
 * Place of a date: in months when every date is a month or longer, which gives months of 28 and of
 * 31 days the same width, else in microseconds.
 *
 * @param instant Date.
 * @param unit Finest unit of the dates.
 */
export function placeOf(instant: Instant, unit: Period): number {
  if (PERIODS.indexOf(unit) > PERIODS.indexOf('month')) return microsOf(instant)
  const { year, month } = dateOf(instant.day)
  return year * 12 + month - 1
}

/**
 * Places the values of a column, none of them missing.
 *
 * @param values Values, each once.
 * @param type Their type.
 * @param field Their column, for the errors.
 * @throws ChartError On a value that is not of the type of its column.
 */
export function placeValues(
  values: readonly Value[],
  type: ChartColumn['type'],
  field: string,
): Placing {
  if (type === 'text') return { kind: 'texts' }
  if (type === 'number') {
    return { kind: 'numbers', at: values.map((value, row) => numberOf(value, field, row)) }
  }
  let unit: Period = 'century'
  const starts = values.map((value, row) => {
    const named = typeof value === 'string' ? readName(value) : null
    if (named === null) throw new ChartError('value-date', { field, row, given: nameOf(value) })
    unit = finer(unit, named.unit)
    return named.start
  })
  return { kind: 'dates', at: starts.map((start) => placeOf(start, unit)), unit }
}

/**
 * Reads a number.
 *
 * @param value Value.
 * @param field Its column.
 * @param row Its row.
 */
function numberOf(value: Value, field: string, row: number): number {
  const read = value === '' ? NaN : Number(value)
  if (!Number.isFinite(read)) {
    throw new ChartError('value-number', { field, row, given: nameOf(value) })
  }
  return read
}
