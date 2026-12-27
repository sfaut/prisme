/**
 * What a chart draws: plain JSON, which an application can save.
 */

export interface ChartSpec {
  kind: 'lines' | 'bars' | 'pie' | 'histogram' | 'ranks' | 'flows'

  /**
   * Left out by a ranking without a period alone, drawn as a podium.
   */
  x?: Dimension
  y: Measure[]

  /**
   * One line, one color of bars... per value of this column.
   */
  series?: Dimension

  /**
   * Names of the series, or of the first level of a pie, in the order wanted. Default: that of the
   * data.
   */
  order?: string[]

  /**
   * Pie only: the levels after `x`, from the center outwards.
   */
  levels?: Dimension[]

  /**
   * Adds the series up, in values or in % of the total.
   */
  stack?: 'values' | 'shares'

  /**
   * Bars only. Default: 'vertical'.
   */
  direction?: 'vertical' | 'horizontal'

  /**
   * Order of X: that of the provider (default), or the greatest value first. Numbers and dates
   * stay in their own order, unless the greatest value is asked first. A pie of texts puts the
   * greatest slice first, unless 'given' is asked.
   */
  sort?: 'given' | 'value'

  /**
   * Ranking only: value of the first rank. Default: 'highest'.
   */
  best?: 'highest' | 'lowest'
}

export type Period =
  | 'century'
  | 'decade'
  | 'year'
  | 'half'
  | 'quarter'
  | 'month'
  | 'week'
  | 'day'
  | 'hour'
  | 'minute'
  | 'second'
  | 'millisecond'
  | 'microsecond'

/**
 * Slices of one length, counted without a break from `origin`.
 */
export interface Slice {
  every: number
  unit: Period
  origin?: string
}

/**
 * Part of a date, all years together.
 */
export type DatePart =
  'quarter' | 'month' | 'week' | 'monthday' | 'weekday' | 'hour' | 'minute' | 'second'

/**
 * Classes of a histogram, by their width or by their number.
 */
export interface Bins {
  width?: number
  count?: number
  min?: number
  max?: number

  /**
   * Classes without a row. Default: 'zero'.
   */
  empty?: 'zero' | 'omit'
}

/**
 * A column that groups the rows.
 */
export interface Dimension {
  field: string

  /**
   * Dates only: one period, or a free slice.
   */
  step?: Period | Slice

  /**
   * Dates only, in place of `step`.
   */
  part?: DatePart

  /**
   * Dates only: bounds of the data. Default: read in them.
   */
  extent?: { from?: string; to?: string }

  /**
   * Numbers only: classes.
   */
  bins?: Bins

  /**
   * Default: 'date' with a step, 'number' for numbers, else 'text'.
   */
  type?: 'number' | 'date' | 'text'

  /**
   * Name shown. Default: that of the column.
   */
  label?: string
}

/**
 * A figure per group.
 */
export interface Measure {
  field: string

  /**
   * 'sum', 'avg'... Without it, the column is drawn as it is.
   */
  compute?: string

  /**
   * Name shown. Default: that of the column.
   */
  label?: string
}
