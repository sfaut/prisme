/**
 * Shapes of a drawing: elements of SVG as plain data, which `draw/` writes in the page or as a
 * text. The layout gives them without a browser.
 */

/**
 * An element of SVG.
 */
export interface Shape {
  name: 'g' | 'line' | 'path' | 'circle' | 'rect' | 'text'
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
  line: string

  /**
   * Background of the chart, around the points.
   */
  surface: string

  /**
   * Notes that call for care.
   */
  warning: string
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
