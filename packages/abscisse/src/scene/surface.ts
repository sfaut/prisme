/**
 * What the reader of a chart can point: one contract for every kind of drawing, whatever its marks
 * and however the keyboard goes through them. The reader (`chart/reader.ts`) knows nothing else.
 */

import { sankeySurface } from './sankey/surface'
import { funnelSurface } from './funnel/surface'
import { drawGuides, type Guides } from './guides'
import { pieSurface } from './pie/surface'
import {
  placesToRead,
  readAt,
  type Reading,
  spotNear,
  tooltipAt,
  type TooltipContent,
} from './reading'
import { radarSurface } from './radar/surface'
import { bumpGuides, podiumSurface } from './ranking/surface'
import type { Box } from './room'
import type { Setting } from './setting'
import type { Plot, Scene } from './shapes'

export type { TooltipContent } from './reading'

/**
 * Where a reading stands: a point, and the room of its mark when it has one.
 */
export interface Anchor {
  x: number
  y: number
  box?: Box
}

/**
 * Drawing that can be read.
 */
export interface Surface {
  /**
   * Way the arrows go from one place to the next, for a screen reader.
   */
  orientation: 'horizontal' | 'vertical'

  /**
   * Places that can be read, in the order of the keyboard.
   */
  places: readonly number[]

  /**
   * What is read under a position, `null` out of the figures.
   */
  find(x: number, y: number): Reading | null

  /**
   * What a click chooses at a position, `null` without a mark there.
   */
  pick(x: number, y: number): Reading | null

  /**
   * Where the tooltip of a reading stands when it does not follow the pointer.
   */
  beside(reading: Reading): Anchor

  /**
   * Where a key leads, `null` for a key that leads nowhere.
   *
   * @param key Key.
   * @param reading What is read, `null` for nothing yet.
   */
  move(key: string, reading: Reading | null): Reading | null

  /**
   * What the tooltip says of a reading.
   */
  content(reading: Reading): TooltipContent

  /**
   * What is drawn over a reading, the pointer at a position.
   */
  guides(reading: Reading, x: number, y: number): Guides
}

/**
 * Gives how to read a drawing, `null` when there is nothing to read.
 *
 * @param scene Drawing.
 * @param setting Settings and texts.
 */
export function surfaceOf(scene: Scene, setting: Setting): Surface | null {
  if (scene.own !== undefined) return scene.own.surface
  if (scene.pie !== undefined) return pieSurface(scene.pie, setting)
  if (scene.sankey !== undefined) return sankeySurface(scene.sankey, setting)
  if (scene.podium !== undefined) return podiumSurface(scene.podium, setting)
  if (scene.funnel !== undefined) return funnelSurface(scene.funnel, setting)
  const { plot, bump, radar } = scene
  if (plot === null) return null
  const surface = plotSurface(scene, plot, setting)
  if (radar !== undefined) return { ...surface, ...radarSurface(scene, radar, plot, setting) }
  if (bump === undefined) return surface
  return { ...surface, guides: (reading) => bumpGuides(bump, plot, reading, setting) }
}

/**
 * Series that the keyboard goes through at a place: in their order, or down their ranks, those
 * without any left out.
 *
 * @param plot Drawing.
 * @param place Place on X.
 */
function seriesInOrder({ model, rankOf, heightOf }: Plot, place: number): number[] {
  const all = [...model.series.keys()]
  if (rankOf === undefined) return all
  return all
    .filter((series) => heightOf(series, place) !== null)
    .toSorted((a, b) => (heightOf(a, place) ?? 0) - (heightOf(b, place) ?? 0))
}

/**
 * Makes readable a drawing along an axis: the arrows move along X, the two others from one series
 * to the next.
 *
 * @param scene Drawing.
 * @param plot Where its figures stand.
 * @param setting Settings and texts.
 */
function plotSurface(scene: Scene, plot: Plot, setting: Setting): Surface {
  const { horizontal, frame, positions } = plot
  const { spots } = scene
  const places = placesToRead(scene)
  const { trigger } = setting.options.tooltip
  return {
    orientation: horizontal ? 'vertical' : 'horizontal',
    places,
    find: (x, y) => readAt(scene, x, y, trigger),
    pick: (x, y) => spotNear(spots, x, y),
    // Beside the highest mark, or that of the series chosen.
    beside({ place, series }) {
      const own = spots.filter((spot) => spot.place === place)
      const [first] = own.toSorted((a, b) => (horizontal ? b.x - a.x : a.y - b.y))
      const mark = own.find((spot) => spot.series === series) ?? first
      const at = positions[place] ?? 0
      const middle = horizontal ? (frame.left + frame.right) / 2 : (frame.top + frame.bottom) / 2
      const along = mark === undefined ? middle : horizontal ? mark.x : mark.y
      const box = mark?.box === undefined ? {} : { box: mark.box }
      return horizontal ? { x: along, y: at, ...box } : { x: at, y: along, ...box }
    },
    move(key, reading) {
      const [before, after, up, down] = horizontal
        ? ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']
        : ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']
      const current = reading ?? { place: places[0] ?? 0, series: -1 }
      if (key === up || key === down) {
        const order = seriesInOrder(plot, current.place)
        const count = order.length
        const step = key === down ? 1 : -1
        const index = order.indexOf(current.series)
        const next = index < 0 ? (step > 0 ? 0 : count - 1) : (index + step + count) % count
        return { ...current, series: order[next] ?? -1 }
      }
      const index = places.indexOf(current.place)
      const page = Math.max(1, Math.round(places.length / 10))
      const moves: Record<string, number> = {
        [before as string]: index - 1,
        [after as string]: reading === null ? 0 : index + 1,
        PageUp: index - page,
        PageDown: index + page,
        Home: 0,
        End: places.length - 1,
      }
      const move = moves[key]
      if (move === undefined) return null
      const place = places[Math.max(0, Math.min(places.length - 1, move))] ?? current.place
      return { ...current, place }
    },
    content: (reading) => tooltipAt(plot, reading, setting),
    guides: (reading, x, y) => drawGuides(plot, reading, horizontal ? x : y, setting),
  }
}
