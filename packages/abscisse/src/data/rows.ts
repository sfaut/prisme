/**
 * Table of a server that answers in rows.
 */

import type { ChartTable, DataQuery, Rows } from '../contracts/data'
import { ChartError } from '../messages'
import { readSource } from './source'
import { nameOfGroup, nameOfMeasure, readNumbers } from './values'

/**
 * Turns the rows a server answers with into the table of a chart: one row per point, computed by
 * the server, under the names of the columns of the question.
 *
 * @param rows Rows of the answer.
 * @param query Question they answer.
 * @throws ChartError When a column is missing, or when two measures of one column cannot be told
 *     apart in a row.
 */
export function tableFromRows(rows: Rows, query: DataQuery): ChartTable {
  const fields = query.measures.map(({ field }) => field)
  const twice = fields.find((field, index) => fields.indexOf(field) !== index)
  if (twice !== undefined) throw new ChartError('column-twice', { field: twice })
  const source = readSource(rows)
  return {
    columns: [
      ...query.groups.map((group) => {
        const values = source.column(group.field)
        const dated = group.type === 'date' || group.period !== undefined
        const numbers = !dated && values.every((value) => typeof value !== 'string')
        const type = dated ? ('date' as const) : (group.type ?? (numbers ? 'number' : 'text'))
        return { name: nameOfGroup(group), type, values }
      }),
      ...query.measures.map((measure) => ({
        name: nameOfMeasure(measure),
        type: 'number' as const,
        values: readNumbers(source.column(measure.field), measure.field),
      })),
    ],
  }
}
