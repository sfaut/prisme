/**
 * What a chart draws: plain JSON, which an application can save.
 */

export interface ChartSpec {
  kind:
    | 'line'
    | 'bar'
    | 'pie'
    | 'histogram'
    | 'ranking'
    | 'sankey'
    | 'radar'
    | 'funnel'
    | 'gauge'
    | 'unit'
    | 'heatmap'

  /**
   * Left out by a ranking without a period, drawn as a podium, by a gauge of one figure, and by
   * units whose parts are the series.
   */
  x?: Dimension
  y: Measure[]

  /**
   * One line, one color of bars, one row of a heatmap... per value of this column. In units, the
   * parts of each drawing, one drawing per value of X.
   */
  series?: Dimension

  /**
   * Names of the series, or of the first level of a pie, in the order wanted. Default: that of the
   * data.
   */
  seriesOrder?: string[]

  /**
   * Pie only: the levels after `x`, from the center outwards.
   */
  levels?: Dimension[]

  /**
   * Adds the series up, in values or in % of the total.
   */
  stack?: 'value' | 'share'

  /**
   * Bars, upright or horizontal, and funnel, whose steps go down or to the right. Default: 'vertical'.
   */
  direction?: 'vertical' | 'horizontal'

  /**
   * Order of X: that of the data (default), or the greatest value first. Numbers and dates
   * stay in their own order, unless the greatest value is asked first. A pie of texts puts the
   * greatest slice first, unless 'data' is asked.
   */
  sort?: 'data' | 'value'

  /**
   * Ranking only: value of the first rank. Default: 'highest'.
   */
  best?: 'highest' | 'lowest'
}

export type Period =
  | 'century'
  | 'decade'
  | 'year'
  | 'half-year'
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
 * Intervals of one length, counted without a break from `origin`.
 */
export interface Interval {
  every: number
  unit: Period
  origin?: string
}

/**
 * Part of a date, all years together.
 */
export type DatePart =
  'quarter' | 'month' | 'week' | 'day-of-month' | 'day-of-week' | 'hour' | 'minute' | 'second'

/**
 * Bins of numbers, by their width or by their number.
 */
export interface Bins {
  /**
   * Wins over the number of bins.
   */
  width?: number

  /**
   * At most, their width being round; exactly between two bounds given. Default: that of the
   * options of the histogram, 20.
   */
  count?: number

  /**
   * Bounds of the bins: the rows beyond are left out, counted and told. Default: read in the
   * data.
   */
  min?: number
  max?: number

  /**
   * Bins without a row: shown with an empty room, or left out, the others then standing side by
   * side. Default: that of the options of the histogram, 'zero'.
   */
  empty?: 'zero' | 'omit'
}

/**
 * A column that groups the rows.
 */
export interface Dimension {
  field: string

  /**
   * Dates only: a slice of time, each month of each year for 'month'; a unit, or an interval.
   */
  period?: Period | Interval

  /**
   * Dates only, in place of `period`: a part that comes back, every January together for 'month'.
   */
  part?: DatePart

  /**
   * Dates only: bounds of the data. Default: read in them.
   */
  extent?: { from?: string; to?: string }

  /**
   * Numbers only: bins, for X alone. A histogram has them without being asked.
   */
  bins?: Bins

  /**
   * Default: 'date' with a period, 'number' for numbers, else 'text'.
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
   * 'sum', 'avg', 'count', 'min' or 'max' on rows and columns; a source may know others. Without
   * it, the column is drawn as it is.
   */
  compute?: string

  /**
   * Name shown. Default: that of the column.
   */
  label?: string
}
