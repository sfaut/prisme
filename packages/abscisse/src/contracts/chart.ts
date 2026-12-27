/**
 * The chart itself: what it is given, and what an application can do with it. One contract, which
 * the wrappers (`vue.ts`, `element.ts`) hand over as it is.
 */

import type { ChartMessage } from '../messages'
import type { ChartData, Value } from './data'
import type { ChartOptions, Size } from './options'
import type { ChartSpec, DatePart } from './spec'

/**
 * What a chart is made of.
 */
export interface ChartInput {
  /**
   * What to draw.
   */
  spec: ChartSpec

  /**
   * The figures: rows, columns, or a source that reads them, a server for example.
   */
  data: ChartData

  /**
   * How to draw it.
   */
  options?: ChartOptions

  /**
   * Text of a value, in the language of the reader. Default: the value as it is, a date without
   * what the row under it says (`01` over `2026`), a share with its sign.
   */
  format?: ValueFormat

  /**
   * Text of a message, in the language of the reader. Default, and for `undefined`: English.
   */
  describe?: (message: ChartMessage) => string | undefined
}

/**
 * Writes a value of a column, for the place where it is shown. `part` is given with a value that
 * stands for a part of a date: 1 is a Monday with `day-of-week`, January with `month`.
 */
export type ValueFormat = (
  value: number | string,
  field: string,
  place: TextPlace,
  part?: DatePart,
) => string

/**
 * Where a value is shown:
 *
 * - `axis`: a figure, a number or a text along an axis;
 * - `tick`: a date along its axis (`2026-01`), whose longer period is written under it;
 * - `tier`: this longer period, a year (`2026`), a month (`2026-01`) or a day (`2026-01-04`);
 * - `share`: a share of the total, from 0 to 100;
 * - `label`: a value whole, beside a mark or in a note;
 * - `tooltip`: a value in the tooltip.
 */
export type TextPlace = 'axis' | 'tick' | 'tier' | 'share' | 'label' | 'tooltip'

/**
 * A chart in the page.
 */
export interface Chart {
  /**
   * Draws again with what changes, and reads the figures only if needed: rows or columns changed
   * in place are given again, `update({ data })`. Without effect once the
   * chart is destroyed. `update({})` draws again as it is, after a change of theme by the page: a
   * text over a color is light or dark after the background.
   */
  update(change: Partial<ChartInput>): void

  /**
   * The drawing as a text, for an export, at a size of its own.
   */
  toSvg(size: Size): string

  /**
   * Listens to the chart. Returns the function that stops listening.
   */
  on<Name extends keyof ChartEvents>(
    event: Name,
    listener: (detail: ChartEvents[Name]) => void,
  ): () => void

  /**
   * Gives the element back as it was, and stops everything under way.
   */
  destroy(): void
}

/**
 * What a chart tells.
 */
export interface ChartEvents {
  /**
   * Click on a mark.
   */
  pick: Picked

  /**
   * The chart waits for its figures, is drawn, has nothing to draw, or cannot be drawn.
   */
  state: ChartState
}

/**
 * The point that was clicked.
 */
export interface Picked {
  /**
   * Value of X, the lower bound of a bin, or the source of a flow.
   */
  x: Value

  /**
   * Name of the series, or the target of a flow.
   */
  series?: string

  /**
   * Pie only: values of the levels after X, down to the slice clicked.
   */
  levels?: Value[]
}

/**
 * What takes a color of its own: a series, a value of X in a pie, or a node of the flows.
 */
export interface DrawnSeries {
  /**
   * Name in the data, by which `colorsByName` and `seriesOrder` call it.
   */
  name: string

  /**
   * Name shown, written by `format`.
   */
  label: string
  color: string
}

/**
 * State of a chart, always shown: never a wrong chart in silence.
 */
export type ChartState =
  | { state: 'waiting' }
  | { state: 'drawn'; series: DrawnSeries[] }
  | { state: 'empty' }
  | { state: 'error'; message: ChartMessage }
