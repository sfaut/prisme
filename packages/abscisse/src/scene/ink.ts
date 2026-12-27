/**
 * Color of a text over a color: light or dark, whichever is read best.
 */

const LIGHT = '#ffffff'
const DARK = '#18181b'

/**
 * Luminance from which a color calls for a dark text. The contrast of WCAG 2 gives black on a
 * plain blue, where white is read better: the threshold is higher than its own, 0.18.
 */
const BRIGHT = 0.3

/**
 * Chooses the color of a text over a hexadecimal color; `null` when the color cannot be read here,
 * as the variable of a page.
 *
 * @param color Color behind the text.
 */
export function inkOn(color: string): string | null {
  const short = /^#([\da-f])([\da-f])([\da-f])[\da-f]?$/i.exec(color)
  const long = /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})(?:[\da-f]{2})?$/i.exec(color)
  const parts = short?.slice(1).map((one) => one + one) ?? long?.slice(1)
  if (parts === undefined) return null
  const [red = 0, green = 0, blue = 0] = parts.map((part) => (parseInt(part, 16) / 255) ** 2.2)
  const light = 0.2126 * red + 0.7152 * green + 0.0722 * blue
  return light > BRIGHT ? DARK : LIGHT
}
