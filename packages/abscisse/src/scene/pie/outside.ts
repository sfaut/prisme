/**
 * Labels around a pie, in a column on each side, joined to their slices by a bent line. They move
 * apart as little as they can, never one over another; without the room for all, those of the
 * smallest slices are left to the tooltip.
 */

import type { Box } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Shape, textAt } from '../shapes'
import { labelOf } from './names'
import type { Slice } from './slices'

/**
 * Height of a label, and distances to the pie of the turn of a line, of its end and of the text.
 */
const ROW = 16
const TURNS = 9
const COLUMN = 18
const AWAY = COLUMN + 5

/**
 * Room above and under the pie, where the labels of its top and of its bottom go.
 */
export const OVER = 12

/**
 * Shortest text worth a label, in pixels, and largest share of the width that a side takes.
 */
const SHORTEST = 28
const WIDEST = 0.34

/**
 * Smallest radius that the labels leave to the pie, as a share of the one it would have alone.
 */
const SMALLEST = 0.5

/**
 * Where a pie stands.
 */
export interface Circle {
  x: number
  y: number
  radius: number
}

/**
 * Whether a drawing has the room for labels on its sides.
 *
 * @param width Width of the drawing.
 * @param height Height left to the pie.
 */
export function hasSides(width: number, height: number): boolean {
  const least = Math.max(0, (Math.min(width, height) / 2 - OVER) * SMALLEST)
  return width / 2 - least - AWAY >= SHORTEST && height >= 2 * ROW
}

/**
 * Radius of a pie that leaves their room to its labels.
 *
 * @param slices Slices that have a label.
 * @param whole Value of the whole circle.
 * @param width Width of the drawing.
 * @param height Height left to the pie.
 * @param setting Settings and texts.
 */
export function radiusBeside(
  slices: readonly Slice[],
  whole: number,
  width: number,
  height: number,
  setting: Setting,
): number {
  const alone = Math.min(width, height) / 2 - OVER
  const texts = slices.map(({ node }) => labelOf(node, whole, width * WIDEST, setting))
  const widest = Math.max(0, ...texts.map(setting.measure))
  return Math.max(alone * SMALLEST, Math.min(alone, width / 2 - AWAY - widest))
}

/**
 * Draws the labels.
 *
 * @param slices Slices that touch the edge.
 * @param whole Value of the whole circle.
 * @param circle Place of the pie.
 * @param limits Top and bottom of the drawing.
 * @param setting Settings and texts.
 * @returns The shapes, and the place of each label, by slice.
 */
export function drawOutside(
  slices: readonly Slice[],
  whole: number,
  circle: Circle,
  limits: readonly [number, number],
  setting: Setting,
): { shapes: Shape[]; places: Map<Slice, Box> } {
  const { theme, measure, size } = setting
  const { x, y, radius } = circle
  const [top, bottom] = [limits[0] + ROW / 2, limits[1] - ROW / 2]
  const most = Math.floor((bottom - top) / ROW) + 1
  const room = size.width / 2 - radius - AWAY
  const shapes: Shape[] = []
  const places = new Map<Slice, Box>()
  for (const side of [1, -1]) {
    const own = slices
      .filter(({ start, end }) => (start + end < 2 * Math.PI ? 1 : -1) === side)
      .toSorted((a, b) => b.node.value - a.node.value)
      .slice(0, most)
      .map((slice) => {
        const middle = (slice.start + slice.end) / 2
        const [along, across] = [Math.sin(middle), -Math.cos(middle)]
        return { slice, along, across, y: y + across * (radius + TURNS) }
      })
      .toSorted((a, b) => a.y - b.y)
    const heights = spread(
      own.map((label) => label.y),
      top,
      bottom,
    )
    own.forEach(({ slice, along, across }, index) => {
      const at = heights[index] as number
      const off = at - y
      const reach = radius + TURNS
      const turn = Math.max(
        Math.abs(along) * reach,
        Math.sqrt(Math.max(0, reach * reach - off * off)),
      )
      const text = labelOf(slice.node, whole, room, setting)
      const start = `${near(x + along * radius)},${near(y + across * radius)}`
      const bend = `${near(x + side * turn)},${near(at)}`
      const column = x + side * (radius + AWAY)
      const width = measure(text)
      shapes.push(
        {
          name: 'path',
          attributes: {
            d: `M${start}L${bend}H${near(x + side * (radius + COLUMN))}`,
            fill: 'none',
            stroke: theme.muted,
            'stroke-opacity': 0.6,
            'pointer-events': 'none',
          },
        },
        textAt(column, at + FONT_SIZE / 3, text, theme.text, side > 0 ? 'start' : 'end'),
      )
      const left = side > 0 ? column : column - width
      places.set(slice, { left, right: left + width, top: at - ROW / 2, bottom: at + ROW / 2 })
    })
  }
  return { shapes, places }
}

/**
 * Moves heights apart by a row at least, each as near as it can be to its own. Labels that touch
 * move together, around the middle of what they ask.
 *
 * @param wanted Heights, in order.
 * @param top Least height.
 * @param bottom Greatest height.
 */
export function spread(wanted: readonly number[], top: number, bottom: number): number[] {
  const groups: { sum: number; count: number }[] = []
  wanted.forEach((height, index) => {
    // Without their rows, heights apart are only heights in order.
    let last = { sum: height - index * ROW, count: 1 }
    let before = groups.at(-1)
    while (before !== undefined && before.sum / before.count >= last.sum / last.count) {
      groups.pop()
      last = { sum: before.sum + last.sum, count: before.count + last.count }
      before = groups.at(-1)
    }
    groups.push(last)
  })
  const highest = bottom - (wanted.length - 1) * ROW
  return groups
    .flatMap(({ sum, count }) => Array.from({ length: count }, () => sum / count))
    .map((height, index) => Math.max(top, Math.min(highest, height)) + index * ROW)
}

/**
 * A position with the digits that a screen shows.
 *
 * @param value Position.
 */
function near(value: number): number {
  return Math.round(value * 100) / 100
}
