/**
 * Check of the table a provider answers with, before anything is drawn from it: a server can
 * answer with anything.
 */

import type { ChartTable, DataQuery } from '../contracts/data'
import { ChartError, nameOf } from '../messages'
import { isRecord } from '../settings/rules'

/**
 * Checks the shape of an answer: its columns, one per group and per measure, all of one length.
 *
 * @param table Answer of a provider.
 * @param query Question it answers.
 * @throws ChartError When it is not a table that answers the question.
 */
export function checkTable(table: unknown, query: DataQuery): ChartTable {
  if (!isRecord(table) || !Array.isArray(table.columns)) {
    throw new ChartError('table-type', { given: nameOf(table) })
  }
  const columns = table.columns as unknown[]
  const expected = query.groups.length + query.measures.length
  if (columns.length !== expected) {
    throw new ChartError('table-columns', { given: columns.length, expected })
  }
  const lengths = columns.map((column, index) => {
    if (!isRecord(column) || !Array.isArray(column.values)) {
      throw new ChartError('data-column', { field: String(index), given: nameOf(column) })
    }
    return { name: String(column.name), length: column.values.length }
  })
  if (lengths.some(({ length }) => length !== lengths[0]?.length)) {
    const written = lengths.map(({ name, length }) => `${name} ${length}`).join(', ')
    throw new ChartError('data-lengths', { lengths: written })
  }
  const { classes } = table
  if (classes !== undefined) {
    const bounds = (one: unknown) =>
      isRecord(one) && Number.isFinite(one.from) && Number.isFinite(one.to)
    const right = Array.isArray(classes) && classes.length === lengths[0]?.length
    if (!right || !classes.every(bounds)) {
      throw new ChartError('table-classes', { given: nameOf(classes) })
    }
  }
  return table as unknown as ChartTable
}
