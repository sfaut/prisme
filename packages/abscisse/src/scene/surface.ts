/**
 * What the reader of a chart can point: one contract for every kind of drawing, whatever its marks
 * and however the keyboard goes through them. The reader (`chart/reader.ts`) knows nothing else.
 */

import { flowSurface } from './flows/surface'
import { drawGuides, type Guides } from './guides'
import { pieSurface } from './pie/surface'
import { placesToRead, readAt, type Reading, spotNear, tellReading, type Told } from './reading'
import type { Setting } from './setting'
import type { Plot, Scene } from './shapes'

export type { Told } from './reading'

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
   * Position beside which the tooltip of a reading stands, without a pointer.
   */
  beside(reading: Reading): { x: number; y: number }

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
  tell(reading: Reading): Told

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
  if (scene.pie !== undefined) return pieSurface(scene.pie, setting)
  if (scene.flows !== undefined) return flowSurface(scene.flows, setting)
  return scene.plot === null ? null : plotSurface(scene, scene.plot, setting)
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
  const { lying, frame, positions, model } = plot
  const { spots } = scene
  const places = placesToRead(scene)
  const { trigger } = setting.options.tooltip
  return {
    orientation: lying ? 'vertical' : 'horizontal',
    places,
    find: (x, y) => readAt(scene, x, y, trigger),
    pick: (x, y) => spotNear(spots, x, y),
    // Beside the highest mark, or that of the series chosen.
    beside({ place, series }) {
      const own = spots.filter((spot) => spot.place === place)
      const [first] = own.toSorted((a, b) => (lying ? b.x - a.x : a.y - b.y))
      const mark = own.find((spot) => spot.series === series) ?? first
      const at = positions[place] ?? 0
      const middle = lying ? (frame.left + frame.right) / 2 : (frame.top + frame.bottom) / 2
      const along = mark === undefined ? middle : lying ? mark.x : mark.y
      return lying ? { x: along, y: at } : { x: at, y: along }
    },
    move(key, reading) {
      const [before, after, up, down] = lying
        ? ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']
        : ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']
      const current = reading ?? { place: places[0] ?? 0, series: -1 }
      if (key === up || key === down) {
        const count = model.series.length
        const step = key === down ? 1 : -1
        const series = current.series < 0 ? (step > 0 ? 0 : count - 1) : current.series + step
        return { ...current, series: (series + count) % count }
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
    tell: (reading) => tellReading(plot, reading, setting),
    guides: (reading, x, y) => drawGuides(plot, reading, lying ? x : y, setting),
  }
}
