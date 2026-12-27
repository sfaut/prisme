/**
 * Shapes of a drawing: elements of SVG as plain data, which `draw/` writes in the page or as a
 * text. The layout gives them without a browser.
 */

import type { DrawnSeries, Picked } from '../contracts/chart'
import type { Frame } from './axes'
import type { SankeyDrawing } from './sankey/surface'
import type { Step } from './funnel/steps'
import type { Model } from './model'
import type { PieDrawing } from './pie/surface'
import type { Radar } from './radar/layout'
import type { BumpLine } from './ranking/bump'
import type { PlacedStanding } from './ranking/podium'
import type { Surface } from './surface'

/**
 * An element of SVG.
 */
export interface Shape {
  name: 'g' | 'line' | 'path' | 'circle' | 'rect' | 'text' | 'mask' | 'image'
  attributes: Readonly<Record<string, number | string>>

  /**
   * Text of the element.
   */
  text?: string

  children?: readonly Shape[]
}

/**
 * A point or a bar of a series, where a click finds it.
 */
export interface Spot {
  x: number
  y: number

  /**
   * Place of its value of X in the model.
   */
  place: number

  /**
   * Place of its series in the model.
   */
  series: number

  /**
   * Room of a bar, where a click finds it anywhere.
   */
  box?: { left: number; right: number; top: number; bottom: number }
}

/**
 * A drawing at a size: its shapes, and its points.
 */
export interface Scene {
  width: number
  height: number
  shapes: Shape[]
  spots: Spot[]

  /**
   * What the drawing shows, in a sentence, for those who do not see it.
   */
  label?: string

  /**
   * What takes a color of its own, in the order of the drawing.
   */
  series: DrawnSeries[]

  /**
   * How to read the figures under the pointer, `null` when there are none.
   */
  plot: Plot | null

  /**
   * How to read a pie, which has no axis.
   */
  pie?: PieDrawing

  /**
   * How to read a Sankey, and its flows in the order they are drawn.
   */
  sankey?: SankeyDrawing & { order: readonly number[] }

  /**
   * How to read a podium.
   */
  podium?: readonly PlacedStanding[]

  /**
   * Lines of the ranks along the periods, for the one pointed.
   */
  bump?: readonly BumpLine[]

  /**
   * Where a radar stands.
   */
  radar?: Radar

  /**
   * Steps of a funnel.
   */
  funnel?: readonly Step[]

  /**
   * How to read a kind that brings its own reading, and what a click on one of its places tells.
   */
  own?: { surface: Surface; pick(place: number): Picked }
}

/**
 * Where the figures of a drawing stand, for what follows the pointer.
 */
export interface Plot {
  /**
   * Figures drawn.
   */
  model: Model
  frame: Frame

  /**
   * Whether the figures go along the width, and the values of X along the height.
   */
  horizontal: boolean
  stacked: boolean

  /**
   * Position of each value of X, and room of each one.
   */
  positions: readonly number[]
  slot: number

  /**
   * Room of one value of X, when they are not all the same.
   */
  widthAt?: (place: number) => number

  /**
   * Position of the figure of a series, `null` without one.
   */
  heightOf(series: number, place: number): number | null

  /**
   * Value at a position of the axis of the figures.
   */
  valueAt(position: number): number

  /**
   * Rank of a series, `null` without one: the tooltip follows it, and the keyboard too.
   */
  rankOf?: (series: number, place: number) => number | null
}

/**
 * Colors and font of what surrounds the figures: those of the page, through its variables.
 */
export interface Theme {
  /**
   * Titles and names.
   */
  text: string

  /**
   * Values of the axes, notes.
   */
  muted: string

  /**
   * Lines of the grid and of the axes.
   */
  axis: string

  /**
   * Background of the chart, around the points.
   */
  surface: string

  /**
   * Notes that call for care.
   */
  warning: string

  /**
   * Background and text of the tooltip, and of the values written on the axes by the guides.
   */
  tooltipSurface: string
  tooltipText: string
  font: string
}

/**
 * Size of the texts, in pixels.
 */
export const FONT_SIZE = 12

/**
 * A text.
 *
 * @param x Position of its anchor.
 * @param y Position of its base line.
 * @param content What it says.
 * @param fill Its color.
 * @param anchor Side of the text that stands at `x`.
 */
export function textAt(
  x: number,
  y: number,
  content: string,
  fill: string,
  anchor: 'start' | 'middle' | 'end' = 'start',
): Shape {
  return { name: 'text', attributes: { x, y, fill, 'text-anchor': anchor }, text: content }
}

/**
 * Parts a text from what it covers, by a ring in the color of the background.
 *
 * @param shape Text.
 * @param theme Colors.
 */
export function withHalo(shape: Shape, { surface }: Theme): Shape {
  const ring = {
    stroke: surface,
    'stroke-width': 3,
    'stroke-linejoin': 'round',
    'paint-order': 'stroke',
  }
  return { ...shape, attributes: { ...shape.attributes, ...ring } }
}
