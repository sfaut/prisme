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
 * @param opacity Opacity of the color, over the background.
 * @param surface Background, hexadecimal; another form counts as white.
 */
export function textColorOn(color: string, opacity = 1, surface = LIGHT): string | null {
  const parts = partsOf(color)
  if (parts === null) return null
  const back = partsOf(surface) ?? [1, 1, 1]
  const [red = 0, green = 0, blue = 0] = parts.map(
    (part, index) => (part * opacity + (back[index] as number) * (1 - opacity)) ** 2.2,
  )
  const light = 0.2126 * red + 0.7152 * green + 0.0722 * blue
  return light > BRIGHT ? DARK : LIGHT
}

/**
 * Red, green and blue of a hexadecimal color, from 0 to 1, `null` for another form.
 *
 * @param color Color.
 */
function partsOf(color: string): number[] | null {
  const short = /^#([\da-f])([\da-f])([\da-f])[\da-f]?$/i.exec(color)
  const long = /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})(?:[\da-f]{2})?$/i.exec(color)
  const parts = short?.slice(1).map((one) => one + one) ?? long?.slice(1)
  return parts?.map((part) => parseInt(part, 16) / 255) ?? null
}
