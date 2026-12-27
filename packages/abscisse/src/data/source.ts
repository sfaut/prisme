/**
 * The data of an application, rows or columns, read one column at a time. The two forms are told
 * apart by their container, without a look at the values: a list holds rows, an object columns.
 */

import type { Columns, Rows, Value } from '../contracts/data'
import { ChartError, nameOf } from '../messages'
import { isRecord } from '../settings/rules'

/**
 * Data read by column.
 */
export interface Source {
  /**
   * Number of rows.
   */
  length: number

  /**
   * Values of a column, `null` where a row has none.
   *
   * @throws ChartError When no row has this column, or when it holds something else than values.
   */
  column(field: string): Value[]
}

/**
 * Reads rows or columns.
 *
 * @param data Data given.
 * @throws ChartError When the data has neither of the two forms.
 */
export function readSource(data: Rows | Columns): Source {
  if (Array.isArray(data)) return fromRows(data)
  if (isRecord(data)) return fromColumns(data)
  throw new ChartError('data-type', { given: nameOf(data) })
}

/**
 * Checks that a value is one of a chart.
 *
 * @param value Value read.
 * @param field Its column.
 * @param row Its row.
 */
function valueOf(value: unknown, field: string, row: number): Value {
  if (value === undefined || value === null) return null
  if (typeof value === 'string' || Number.isFinite(value)) return value as Value
  throw new ChartError('value-type', { field, row, given: nameOf(value) })
}

/**
 * Error of a column that the data does not have.
 *
 * @param field Column asked.
 * @param known Columns of the data.
 */
function unknown(field: string, known: Iterable<string>): ChartError {
  return new ChartError('column-unknown', { field, known: [...known].join(', ') })
}

/**
 * Reads rows. A column that some rows lack is `null` there.
 *
 * @param rows Rows.
 */
function fromRows(rows: Rows): Source {
  const names = new Set<string>()
  rows.forEach((row, index) => {
    if (!isRecord(row)) throw new ChartError('data-row', { row: index, given: nameOf(row) })
    for (const name of Object.keys(row)) names.add(name)
  })
  return {
    length: rows.length,
    column(field) {
      if (rows.length > 0 && !names.has(field)) throw unknown(field, names)
      return rows.map((row, index) =>
        valueOf(Object.hasOwn(row, field) ? row[field] : null, field, index),
      )
    },
  }
}

/**
 * Reads columns, all of one length.
 *
 * @param columns Columns.
 */
function fromColumns(columns: Record<string, unknown>): Source {
  const entries = Object.entries(columns).map(([field, values]): [string, unknown[]] => {
    if (!Array.isArray(values)) {
      throw new ChartError('data-column', { field, given: nameOf(values) })
    }
    return [field, values]
  })
  const length = entries[0]?.[1].length ?? 0
  if (entries.some(([, values]) => values.length !== length)) {
    const lengths = entries.map(([field, values]) => `${field} ${values.length}`).join(', ')
    throw new ChartError('data-lengths', { lengths })
  }
  const lists = new Map(entries)
  return {
    length,
    column(field) {
      const values = lists.get(field)
      if (values !== undefined) return values.map((value, row) => valueOf(value, field, row))
      if (length > 0) throw unknown(field, lists.keys())
      return []
    },
  }
}
