/**
 * What a layout needs besides the figures, shared by the modules that place them.
 */

import type { ValueFormat } from '../contracts/chart'
import type { Size } from '../contracts/options'
import type { ChartSpec } from '../contracts/spec'
import type { ChartMessage } from '../messages'
import type { CompleteOptions } from '../settings/schema'
import type { TextMeasure } from './measure'
import type { Key } from './pie/tree'
import type { Theme } from './shapes'

/**
 * Room between a value and the axis it names.
 */
export const GAP = 8

/**
 * What a layout needs besides the figures.
 */
export interface Setting {
  spec: ChartSpec
  options: CompleteOptions
  size: Size
  theme: Theme
  measure: TextMeasure
  format: ValueFormat

  /**
   * Size of a pixel of the screen, in units of the drawing: 0.8 on a screen at 125%. Default: 1.
   */
  pixel?: number

  /**
   * Start of the names given to elements of the drawing, unique in the page. Default: 'abscisse'.
   */
  id?: string

  /**
   * Text of a message, for the notes written under the drawing: they follow it into an export.
   */
  describe: (message: ChartMessage) => string

  /**
   * Color of a text over a color, itself more or less opaque over the background, `null` when that
   * color cannot be read. Default: from its digits, on a white background.
   */
  ink?: (color: string, opacity?: number) => string | null

  /**
   * Pie only: way to the slice zoomed on. Default: the whole pie.
   */
  zoom?: readonly Key[]

  /**
   * Room kept above the figures, for the title and the legend. Default: none.
   */
  above?: number
}
