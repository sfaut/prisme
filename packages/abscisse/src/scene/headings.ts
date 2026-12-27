/**
 * Title and subtitle: above the legend and the figures, which leave them their room. They are part
 * of the drawing, and follow it into an export.
 */

import { given } from '../settings/words'
import type { CompleteOptions } from '../settings/schema'
import type { Setting } from './setting'
import { FONT_SIZE, type Shape, textAt } from './shapes'
import { cut, wrap } from './texts'

/**
 * Height of a line, as a share of that of its letters, and room under the last one.
 */
const LINE_HEIGHT = 1.3
const UNDER = 8

/**
 * Height of the letters above their base line, accents included, as a share of their size.
 */
const ASCENT = 1.1

/**
 * Width of a bold text compared with the same one in regular letters, at most in the usual fonts:
 * the texts are measured in regular letters.
 */
const BOLD = 1.12

/**
 * Largest share of the height that they take, in a small drawing.
 */
const HIGHEST = 0.4

/**
 * Prepares the title and the subtitle: the height they take, and their shapes.
 *
 * @param setting Settings, size and texts.
 */
export function prepareHeadings(setting: Setting): { height: number; shapes: Shape[] } {
  const { options, theme, size } = setting
  const shapes: Shape[] = []
  let y = 0
  for (const [heading, color] of [
    [options.title, theme.text],
    [options.subtitle, theme.muted],
  ] as const) {
    if (heading.text === '') continue
    const step = heading.fontSize * LINE_HEIGHT
    const room = Math.floor((size.height * HIGHEST - y) / step)
    // The first line of the title stays, however small the drawing.
    const lines = linesOf(heading, shapes.length === 0 ? Math.max(1, room) : room, setting)
    for (const line of lines) {
      shapes.push(write(line, y + heading.fontSize * ASCENT, heading, color, size.width))
      y += step
    }
  }
  return { height: shapes.length === 0 ? 0 : Math.ceil(y) + UNDER, shapes }
}

/**
 * Lines of a heading, the last one cut when the others do not fit.
 *
 * @param heading Heading.
 * @param most Most lines that it can take.
 * @param setting Size and texts.
 */
function linesOf(
  { text, fontSize, bold }: CompleteOptions['title'],
  most: number,
  { size: { width }, measure }: Setting,
): string[] {
  const scaled = (value: string) => (measure(value) * fontSize * (bold ? BOLD : 1)) / FONT_SIZE
  const lines = wrap(text, width, scaled)
  if (lines.length <= most) return lines
  if (most < 1) return []
  const rest = `${lines.slice(most - 1).join(' ')}…`
  return [...lines.slice(0, most - 1), cut(rest, width, scaled)]
}

/**
 * Writes a line of a heading.
 *
 * @param line Text.
 * @param y Its base line.
 * @param heading Settings of the heading.
 * @param color Its color by default.
 * @param width Width of the drawing.
 */
function write(
  line: string,
  y: number,
  { align, fontSize, bold, color: own }: CompleteOptions['title'],
  color: string,
  width: number,
): Shape {
  const [x, anchor] = (
    { left: [0, 'start'], center: [width / 2, 'middle'], right: [width, 'end'] } as const
  )[align]
  const shape = textAt(x, y, line, given(own) ?? color, anchor)
  const font = { 'font-size': fontSize, ...(bold ? { 'font-weight': 600 } : {}) }
  return { ...shape, attributes: { ...shape.attributes, ...font } }
}
