/**
 * Selected rows shown as text in the data explorer: each row with its
 * selected cells, one paragraph per cell, under the name of its column.
 * This module defines the rows the grid gives and the text the copy button
 * puts in the clipboard, a row after the other, each under a separator that
 * names it.
 */

import { NULL_TEXT } from '@/components/result/resultGrid'

/**
 * Selected cell of a row: the name of its column and its value, `null` for
 * NULL.
 */
export interface DataField {
  column: string
  value: string | null
}

/**
 * Selected row: its number in the grid (from 1) and its selected cells, in
 * the displayed order of the columns.
 */
export interface DataRecord {
  row: number
  fields: DataField[]
}

/**
 * Line that opens a row in the copied text.
 *
 * @param row Number of the row in the grid.
 */
export function recordSeparator(row: number): string {
  return `******** Ligne No ${row} ********`
}

/**
 * Text of the rows, for the clipboard: each row under its separator, then
 * one `column: value` per cell, the line breaks of the values kept.
 *
 * @param records Selected rows.
 */
export function recordsText(records: DataRecord[]): string {
  return records
    .flatMap((record) => [
      recordSeparator(record.row),
      ...record.fields.map((field) => `${field.column}: ${field.value ?? NULL_TEXT}`),
    ])
    .join('\n')
}

/**
 * Tells whether two lists of rows are the same, cell by cell.
 *
 * @param a First list.
 * @param b Second list.
 */
export function sameRecords(a: DataRecord[], b: DataRecord[]): boolean {
  return (
    a.length === b.length &&
    a.every((record, index) => {
      const other = b[index]!
      return (
        record.row === other.row &&
        record.fields.length === other.fields.length &&
        record.fields.every(
          (field, position) =>
            field.column === other.fields[position]!.column &&
            field.value === other.fields[position]!.value,
        )
      )
    })
  )
}
