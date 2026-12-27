/**
 * Width of the texts, on which the layout depends: measured by the browser, or estimated where
 * there is none (a server, the tests), always the same way.
 */

import { FONT_SIZE } from './shapes'

/**
 * Gives the width of a text, in pixels.
 */
export type TextMeasure = (text: string) => number

/**
 * Widths of the characters of a sans serif font, as shares of its size, by class.
 */
const WIDTHS: readonly (readonly [RegExp, number])[] = [
  [/[iIjl.,:;'’|!\u00a0\u202f ]/, 0.28],
  [/[frt()[\]/\\-]/, 0.36],
  [/[mwMW%@—…]/, 0.88],
  [/[A-ZÀ-Þ]/, 0.68],
]

/**
 * Estimates the width of a text without a browser.
 *
 * @param text Text.
 */
export const estimate: TextMeasure = (text) =>
  [...text].reduce(
    (width, one) => width + (WIDTHS.find(([form]) => form.test(one))?.[1] ?? 0.55) * FONT_SIZE,
    0,
  )

/**
 * Measures the texts in the font of the page, or estimates them where the browser cannot.
 *
 * @param font Family of the font.
 */
export function measureIn(font: string): TextMeasure {
  const context =
    typeof OffscreenCanvas === 'undefined' ? null : new OffscreenCanvas(1, 1).getContext('2d')
  if (context === null) return estimate
  context.font = `${FONT_SIZE}px ${font}`
  const known = new Map<string, number>()
  return (text) => {
    const width = known.get(text) ?? context.measureText(text).width
    known.set(text, width)
    return width
  }
}
