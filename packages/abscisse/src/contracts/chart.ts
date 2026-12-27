/**
 * The chart itself: what it is given, and what an application can do with it. One contract, which
 * the wrappers (`vue.ts`, `element.ts`) hand over as it is.
 */

import type { ChartMessage } from '../messages'
import type { DataProvider, Value } from './data'
import type { ChartOptions, Size } from './options'
import type { ChartSpec } from './spec'

/**
 * What a chart is made of.
 */
export interface ChartInput {
  /**
   * What to draw.
   */
  spec: ChartSpec

  /**
   * Where the figures come from.
   */
  provider: DataProvider

  /**
   * How to draw it.
   */
  options?: ChartOptions

  /**
   * Text of a value, in the language of the reader. Default: the value as it is.
   */
  format?: ValueFormat

  /**
   * Text of a message, in the language of the reader. Default, and for `undefined`: English.
   */
  describe?: (message: ChartMessage) => string | undefined
}

/**
 * Writes a value of a column, for the place where it is shown.
 */
export type ValueFormat = (value: number | string, field: string, place: TextPlace) => string

/**
 * Where a value is shown.
 */
export type TextPlace = 'axis' | 'label' | 'tooltip'

/**
 * A chart in the page.
 */
export interface Chart {
  /**
   * Draws again with what changes, and reads the figures only if needed. Without effect once the
   * chart is destroyed.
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
  x: Value
  series?: string
}

/**
 * State of a chart, always shown: never a wrong chart in silence.
 */
export type ChartState =
  | { state: 'waiting' }
  | { state: 'drawn' }
  | { state: 'empty' }
  | { state: 'error'; message: ChartMessage }
