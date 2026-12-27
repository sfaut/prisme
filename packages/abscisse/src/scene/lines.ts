/**
 * Drawing of the kind `lines`: one line per series, cut where a figure is missing.
 */

import { scalePoint, type ScaleLinear } from 'd3-scale'
import { line } from 'd3-shape'

import type { SettledOptions } from '../settings/schema'
import type { Frame } from './axes'
import type { Model } from './model'
import type { Shape, Spot } from './shapes'

/**
 * Position of each value of X, spread over the room of the figures.
 *
 * @param count Number of values.
 * @param frame Room of the figures.
 */
export function positionsOf(count: number, frame: Frame): number[] {
  const places = Array.from({ length: count }, (_, place) => place)
  const scale = scalePoint(places, [frame.left, frame.right])
  return places.map((place) => scale(place) as number)
}

/**
 * Draws the lines, and gives their points.
 *
 * @param model Figures.
 * @param positions Position of each value of X.
 * @param scale Scale of the figures.
 * @param options Settings.
 */
export function drawLines(
  model: Model,
  positions: readonly number[],
  scale: ScaleLinear<number, number>,
  options: SettledOptions,
): { shapes: Shape[]; spots: Spot[] } {
  const spots: Spot[] = []
  const shapes = model.series.flatMap(({ values, absent, color }, series) => {
    const points = values.map((value, place) =>
      value === null || (absent[place] === true && options.absent === 'cut')
        ? null
        : { x: positions[place] as number, y: scale(value), place, series },
    )
    const stroke = options.colors[color % options.colors.length] ?? 'currentColor'
    // A point without a neighbour makes no line: a disc shows it.
    const alone = points.filter(
      (point, place): point is Spot => point !== null && !points[place - 1] && !points[place + 1],
    )
    spots.push(...points.filter((point) => point !== null))
    const path = line<Spot | null>(
      (point) => point?.x ?? 0,
      (point) => point?.y ?? 0,
    ).defined((point) => point !== null)
    return [
      {
        name: 'path' as const,
        attributes: {
          d: path(points) ?? '',
          fill: 'none',
          stroke,
          'stroke-width': options.line.width,
          'stroke-linejoin': 'round',
        },
      },
      ...alone.map(({ x, y }) => ({
        name: 'circle' as const,
        attributes: { cx: x, cy: y, r: options.line.width + 1, fill: stroke },
      })),
    ]
  })
  return { shapes, spots }
}
