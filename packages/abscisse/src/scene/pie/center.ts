/**
 * What the hole of a donut shows: the total, the name of the figure, or both. In a slice zoomed on,
 * its name comes first, and a click there goes back.
 */

import type { Setting } from '../setting'
import { FONT_SIZE, type Shape } from '../shapes'
import { cut } from '../texts'
import { sliceNameOf } from './names'
import type { Circle } from './outside'
import type { Focus } from './slices'
import type { PieModel } from './tree'

/**
 * Radius under which a hole holds no text.
 */
const SMALLEST = 24

/**
 * Largest height of the total, and its share of the radius of the hole.
 */
const TALLEST = 26
const SHARE = 0.42

/**
 * Room between two lines.
 */
const BETWEEN = 4

/**
 * Draws the center.
 *
 * @param model Figures.
 * @param focus Slice in the center.
 * @param hole Place of the hole.
 * @param setting Settings and texts.
 */
export function drawCenter(
  { measure: figure }: PieModel,
  { node, path }: Focus,
  { x, y, radius }: Circle,
  setting: Setting,
): Shape[] {
  const { options, theme, measure, format } = setting
  const { center } = options.pie
  if (radius < SMALLEST) return []
  const room = radius * 1.7
  const lines: { text: string; size: number; strong: boolean }[] = []
  const small = (text: string) =>
    lines.push({ text: cut(text, room, measure), size: FONT_SIZE, strong: false })
  if (path.length > 0) small(`‹ ${sliceNameOf(node, setting)}`)
  else if (center === 'title' || center === 'both') small(figure.name)
  if (center === 'total' || center === 'both') {
    const text = format(node.value, figure.field, 'label')
    const fits = (FONT_SIZE * radius * 1.6) / Math.max(1, measure(text))
    lines.push({ text, size: Math.min(TALLEST, radius * SHARE, fits), strong: true })
  }
  const height = lines.reduce((sum, { size }) => sum + size + BETWEEN, -BETWEEN)
  let top = y - height / 2
  return lines.map(({ text, size, strong }): Shape => {
    // The digits and the capitals take about 0.72 of the size of the letters.
    const base = top + size * 0.86
    top += size + BETWEEN
    return {
      name: 'text',
      attributes: {
        x,
        y: base,
        fill: strong ? theme.text : theme.muted,
        'text-anchor': 'middle',
        'font-size': size,
        'pointer-events': 'none',
        ...(strong ? { 'font-weight': 600 } : {}),
      },
      text,
    }
  })
}
