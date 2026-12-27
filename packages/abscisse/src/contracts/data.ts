/**
 * Where the figures come from: the question a chart asks, and the table a provider answers with.
 */

import type { DatePart, Dimension, Measure, Period } from './spec'

export interface DataProvider {
  /**
   * What it can compute.
   */
  capabilities: {
    computes: string[]
    steps: Period[]

    /**
     * Free slices, parts of dates, classes of numbers. Default: none.
     */
    slices?: boolean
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
  absent?: number[]

  /**
   * First and last dates of the data, when X groups dates.
   */
  extent?: { from: string; to: string }

  /**
   * What the drawing must tell: rows left out, result cut.
   */
  notes?: { code: string; count: number }[]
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
