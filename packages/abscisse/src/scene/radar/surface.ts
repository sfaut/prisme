/**
 * Reading of a radar: the spoke nearest to the pointer, by its direction, then the nearest series.
 */

import { colorOf } from '../legend'
import { type Reading, spotNear } from '../reading'
import type { Setting } from '../setting'
import type { Plot, Scene, Shape } from '../shapes'
import type { Surface } from '../surface'
import type { Radar } from './layout'

/**
 * How far around the radar the pointer still reads it.
 */
const AROUND = 12

/**
 * What a radar reads in its own way; the rest is that of a drawing along an axis.
 *
 * @param scene Drawing.
 * @param radar Where it stands.
 * @param plot Its figures.
 * @param setting Settings and colors.
 */
export function radarSurface(
  { spots }: Scene,
  { center, radius, spokes }: Radar,
  { model }: Plot,
  setting: Setting,
): Pick<Surface, 'find' | 'beside' | 'guides'> {
  const { options, theme } = setting
  const marksAt = (place: number) => spots.filter((spot) => spot.place === place)
  const guide = options.guides.x.line
  return {
    find(x, y): Reading | null {
      if (options.tooltip.trigger === 'mark') {
        const spot = spotNear(spots, x, y)
        return spot === null ? null : { place: spot.place, series: spot.series }
      }
      const [across, down] = [x - center.x, y - center.y]
      if (Math.hypot(across, down) > radius + AROUND) return null
      const toward = (place: number) => {
        const spoke = spokes[place] ?? { x: 0, y: 0 }
        return spoke.x * across + spoke.y * down
      }
      const place = [...spokes.keys()].reduce((best, one) =>
        toward(one) > toward(best) + 1e-9 ? one : best,
      )
      const away = (spot: { x: number; y: number }) => Math.hypot(spot.x - x, spot.y - y)
      const [nearest] = marksAt(place).toSorted((a, b) => away(a) - away(b))
      return { place, series: nearest?.series ?? -1 }
    },
    beside({ place, series }) {
      const own = marksAt(place)
      const far = ({ x, y }: { x: number; y: number }) => Math.hypot(x - center.x, y - center.y)
      const [farthest] = own.toSorted((a, b) => far(b) - far(a))
      const { x, y } = own.find((spot) => spot.series === series) ?? farthest ?? center
      return { x, y }
    },
    guides({ place }) {
      const spoke = spokes[place] ?? { x: 0, y: 0 }
      const line: Shape = {
        name: 'line',
        attributes: {
          x1: center.x,
          y1: center.y,
          x2: center.x + spoke.x * radius,
          y2: center.y + spoke.y * radius,
          stroke: theme.muted,
          'stroke-dasharray': guide === 'dashed' ? '4 4' : 'none',
        },
      }
      const ring = { stroke: theme.surface, 'stroke-width': 2 }
      return {
        under: guide === 'none' ? [] : [line],
        over: marksAt(place).map(({ x, y, series }) => ({
          name: 'circle',
          attributes: { cx: x, cy: y, r: 4.5, fill: colorOf(model, series, setting), ...ring },
        })),
      }
    },
  }
}
