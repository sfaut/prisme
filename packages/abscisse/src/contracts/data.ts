/**
 * Where the figures come from: rows or columns in the page, or a source, which answers
 * the question a chart asks with a table.
 */

import type { DatePart, Dimension, Measure, Period } from './spec'

/**
 * What a chart is given: rows or columns, drawn as they are or computed as the `spec` asks, or a
 * source.
 */
export type ChartData = Rows | Columns | DataSource

/**
 * Reads the figures of a chart where they are: a server, a database.
 */
export interface DataSource {
  /**
   * What it can compute.
   */
  capabilities: {
    computes: string[]
    periods: Period[]

    /**
     * Free slices, parts of dates, classes of numbers. Default: none.
     */
    intervals?: boolean
    parts?: DatePart[]
    bins?: boolean
  }

  read(query: DataQuery, signal: AbortSignal): Promise<ChartTable>
}

export interface DataQuery {
  groups: Dimension[]
  measures: Measure[]
}

/**
 * The answer: the groups, then the measures, in the order of the query.
 */
export interface ChartTable {
  columns: ChartColumn[]

  /**
   * Indexes of the rows added for a period without data.
   */
  empty?: number[]

  /**
   * First and last dates of the data, when X groups dates.
   */
  extent?: { from: string; to: string }

  /**
   * Bounds of the class of each row, when X groups numbers by classes. The values of X are then
   * the lower ones.
   */
  bins?: Bin[]

  /**
   * What the drawing must tell: rows left out, result cut.
   */
  notes?: { code: string; count: number }[]
}

/**
 * A class of numbers, from its lower bound to its upper one, which belongs to the next class.
 */
export interface Bin {
  from: number
  to: number
}

/**
 * A value of the figures. A date is a text, written year first (`2026-01-04 10:27:31`).
 */
export type Value = number | string | null

/**
 * Rows, one object each.
 */
export type Rows = Record<string, Value>[]

/**
 * Columns, one list of values each.
 */
export type Columns = Record<string, Value[]>

export interface ChartColumn {
  name: string
  type: 'number' | 'date' | 'text'
  values: Value[]
}
