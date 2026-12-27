/**
 * Outline of a series around a radar: closed when each spoke has its figure, else cut, joined or
 * dashed where one is missing, as a line along an axis.
 */

import type { Setting } from '../setting'
import type { Shape } from '../shapes'
import type { Point } from './layout'

/**
 * Draws a series.
 *
 * @param points Point on each spoke, `null` without a figure.
 * @param color Color of the series.
 * @param setting Settings.
 */
export function drawOutline(
  points: readonly (Point | null)[],
  color: string,
  { options, theme }: Setting,
): { area: Shape[]; line: Shape[] } {
  const { missing, area, areaOpacity, width, points: shown } = options.radar
  const known = points.flatMap((point, place) => (point === null ? [] : [{ point, place }]))
  const count = points.length
  const sides =
    known.length < 2
      ? []
      : known.map((from, index) => {
          const to = known[(index + 1) % known.length] ?? from
          return { from, to, whole: (from.place + 1) % count === to.place }
        })
  const whole = sides.length === count
  const joined = missing === 'join' || missing === 'dashed'
  const text = ({ x, y }: Point) => `${x},${y}`
  const drawn = sides.filter((side) => side.whole || missing === 'join')
  const dashed = missing === 'dashed' ? sides.filter((side) => !side.whole) : []
  const ring = `M${known.map(({ point }) => text(point)).join('L')}Z`
  const stroke = {
    fill: 'none',
    stroke: color,
    'stroke-width': width,
    'stroke-linejoin': 'round',
    'stroke-linecap': 'round',
  }
  const path = (list: typeof sides) =>
    list.map(({ from, to }) => `M${text(from.point)}L${text(to.point)}`).join('')
  // A point without a neighbor would not be seen.
  const alone = known.filter(
    ({ place }) =>
      !joined &&
      !sides.some((side) => side.whole && (side.from.place === place || side.to.place === place)),
  )
  const discs = shown === 'all' ? known : alone
  return {
    area:
      area && (whole || joined) && known.length > 2
        ? [{ name: 'path', attributes: { d: ring, fill: color, 'fill-opacity': areaOpacity } }]
        : [],
    line: [
      ...(whole
        ? [{ name: 'path' as const, attributes: { d: ring, ...stroke } }]
        : drawn.length > 0
          ? [{ name: 'path' as const, attributes: { d: path(drawn), ...stroke } }]
          : []),
      ...(dashed.length > 0
        ? [
            {
              name: 'path' as const,
              attributes: { d: path(dashed), ...stroke, 'stroke-dasharray': '2 6' },
            },
          ]
        : []),
      ...discs.map(({ point }): Shape => ({
        name: 'circle',
        attributes: {
          cx: point.x,
          cy: point.y,
          r: width + 1.5,
          fill: color,
          stroke: theme.surface,
          'stroke-width': 1.5,
        },
      })),
    ],
  }
}
