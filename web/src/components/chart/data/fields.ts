/**
 * Columns of a result, as a chart chooses among them: each by a name of its own, which the saved
 * choices keep (`docs/roadmaps/ABSCISSE.md`, step 13).
 */

import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { TypeFamily } from '@/api/generated/TypeFamily'

import { isNumeric, ROWS } from '../pivotProvider'

/**
 * No column, where a choice can be left out.
 */
export const NONE = '*none'

/**
 * The series are the years of X, whose dates are grouped all years together.
 */
export const YEARS = '*years'

/**
 * A column.
 */
export interface Field {
  /**
   * Its name, told apart from the others of the result: `id (2)`.
   */
  name: string
  family: TypeFamily
}

/**
 * Columns of a result.
 *
 * @param names Their names, two of which may be the same.
 * @param types Their types.
 */
export function fieldsOf(names: readonly string[], types: readonly ColumnTypeInfo[]): Field[] {
  // A column named as one of the choices must not be taken for it.
  const taken = new Set([ROWS, NONE, YEARS])
  return names.map((name, index) => {
    let own = name
    for (let rank = 2; own === '' || taken.has(own); rank++) {
      own = `${name} (${rank})`.trim()
    }
    taken.add(own)
    return { name: own, family: types[index]?.family ?? 'other' }
  })
}

/**
 * Does a column hold dates that a chart groups by period?
 *
 * @param field Column.
 */
export function isDated({ family }: Field): boolean {
  return family === 'date' || family === 'datetime'
}

/**
 * Does a column hold numbers?
 *
 * @param field Column.
 */
export function isNumber({ family }: Field): boolean {
  return isNumeric(family)
}

/**
 * Does a column hold figures: numbers that are neither years nor identifiers?
 *
 * @param field Column.
 */
export function isFigure(field: Field): boolean {
  return isNumber(field) && field.family !== 'year' && !/(^|[_\s])id( \(\d+\))?$/i.test(field.name)
}
