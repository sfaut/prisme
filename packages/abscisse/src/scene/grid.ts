/**
 * The pixels of the screen: an edge that falls between two of them is blurred, and two thin spaces
 * of the same width look different.
 */

/**
 * Places and widths in whole pixels of the screen, in units of the drawing.
 */
export interface Grid {
  /**
   * The nearest edge of a pixel.
   */
  near(value: number): number

  /**
   * The greatest width in whole pixels under one, one pixel at least.
   */
  down(width: number): number

  /**
   * The width of a line, one pixel at least.
   */
  line(width: number): number
}

/**
 * Gives the grid of a screen.
 *
 * @param pixel Size of a pixel of the screen, in units of the drawing.
 */
export function gridOf(pixel = 1): Grid {
  return {
    near: (value) => Math.round(value / pixel) * pixel,
    // A width that is whole already stays so, whatever the rounding of its division.
    down: (width) => Math.max(1, Math.floor(width / pixel + 1e-6)) * pixel,
    line: (width) => Math.max(1, Math.round(width / pixel)) * pixel,
  }
}
