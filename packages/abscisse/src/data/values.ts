/**
 * Values of the figures: reading of the numbers, and names of the columns of an answer.
 */

import type { Value } from '../contracts/data'
import type { Dimension, Measure } from '../contracts/spec'
import { ChartError, nameOf } from '../messages'

/**
 * A number in a text, as a server writes a decimal that JSON would round.
 */
const NUMBER = /^\s*[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?\s*$/i

/**
 * Reads the numbers of a column.
 *
 * @param values Values of the column.
 * @param field Its name.
 * @throws ChartError On a value that is not a number, which it names with its row.
 */
export function readNumbers(values: readonly Value[], field: string): (number | null)[] {
  return values.map((value, row) => {
    if (value === null || typeof value === 'number') return value
    const read = NUMBER.test(value) ? Number(value) : NaN
    if (!Number.isFinite(read)) {
      throw new ChartError('value-number', { field, row, given: nameOf(value) })
    }
    return read
  })
}

/**
 * Name shown of a group.
 *
 * @param group Group.
 */
export function nameOfGroup(group: Dimension): string {
  return group.label ?? group.field
}

/**
 * Name shown of a measure: `amount`, or `sum(amount)`.
 *
 * @param measure Measure.
 */
export function nameOfMeasure({ field, compute, label }: Measure): string {
  return label ?? (compute === undefined ? field : `${compute}(${field})`)
}
