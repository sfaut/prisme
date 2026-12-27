/**
 * Reading of a drawing: the point of X under the pointer, and what the tooltip and a screen reader
 * say of it. No browser is needed.
 */

import { textOfX } from './kinds'
import { colorOf } from './legend'
import type { Model } from './model'
import { isDense } from './reduce'
import type { Setting } from './setting'
import type { Plot, Scene, Spot } from './shapes'

/**
 * Farthest distance of the pointer from a mark, in pixels: a finger is wide.
 */
const REACH = 24

/**
 * How far around the figures the pointer still reads them.
 */
const AROUND = 12

/**
 * Most series told at once: the others are counted.
 */
const MOST = 24

/**
 * What is read: a place on X, and the series pointed, -1 without one.
 */
export interface Reading {
  place: number
  series: number
}

/**
 * A line of the tooltip.
 */
export interface Row {
  name: string
  color: string
  value: string
  share: string
  pointed: boolean
}

/**
 * What the tooltip says.
 */
export interface TooltipContent {
  title: string
  rows: Row[]

  /**
   * Total of the series, `null` when it is not asked for.
   */
  total: { name: string; value: string; share: string } | null

  /**
   * Series left out for want of room.
   */
  more: number
}

/**
 * The mark nearest to a position, `null` when none is near.
 *
 * @param spots Marks.
 * @param x Position.
 * @param y Position.
 */
export function spotNear(spots: readonly Spot[], x: number, y: number): Spot | null {
  let nearest: Spot | null = null
  let distance = REACH
  for (const spot of spots) {
    const { left, right, top, bottom } = spot.box ?? {
      left: spot.x,
      right: spot.x,
      top: spot.y,
      bottom: spot.y,
    }
    const away = Math.hypot(Math.max(left - x, 0, x - right), Math.max(top - y, 0, y - bottom))
    if (away <= distance) [nearest, distance] = [spot, away]
  }
  return nearest
}

/**
 * Whether a drawing has more places than pixels: only those of its marks are read, which keep the
 * peaks.
 *
 * @param plot Drawing.
 */
function isCrowded({ positions, frame }: Plot): boolean {
  return isDense(positions.length, frame.right - frame.left)
}

/**
 * Places that can be read one after another with the keyboard.
 *
 * @param scene Drawing.
 */
export function placesToRead({ plot, spots }: Scene): number[] {
  if (plot === null) return []
  if (isCrowded(plot)) {
    return [...new Set(spots.map(({ place }) => place))].toSorted((a, b) => a - b)
  }
  return [...plot.positions.keys()].filter((place) => isShown(plot, place))
}

/**
 * Whether a place lies between the bounds of X.
 *
 * @param plot Drawing.
 * @param place Place.
 */
function isShown({ positions, frame, horizontal }: Plot, place: number): boolean {
  const at = positions[place] ?? NaN
  const [start, end] = horizontal ? [frame.top, frame.bottom] : [frame.left, frame.right]
  return at >= start - 0.01 && at <= end + 0.01
}

/**
 * Reads what is under the pointer, `null` when it is out of the figures.
 *
 * @param scene Drawing.
 * @param x Position of the pointer.
 * @param y Position of the pointer.
 * @param trigger What answers: a position on X, or a mark alone.
 */
export function readAt(
  scene: Scene,
  x: number,
  y: number,
  trigger: 'x' | 'mark' | 'none',
): Reading | null {
  const { plot, spots } = scene
  if (plot === null) return null
  if (trigger === 'mark') {
    const spot = spotNear(spots, x, y)
    return spot === null ? null : { place: spot.place, series: spot.series }
  }
  const { left, right, top, bottom } = plot.frame
  if (x < left - AROUND || x > right + AROUND) return null
  if (y < top - AROUND || y > bottom + AROUND) return null
  const place = isCrowded(plot) ? crowdedPlace(spots, x, y, plot.horizontal) : placeAt(plot, x, y)
  return place === null ? null : { place, series: seriesAt(scene, place, x, y) }
}

/**
 * The place nearest to the pointer.
 *
 * @param plot Drawing.
 * @param x Position of the pointer.
 * @param y Position of the pointer.
 */
function placeAt(plot: Plot, x: number, y: number): number | null {
  const pointer = plot.horizontal ? y : x
  let nearest: number | null = null
  let distance = Infinity
  plot.positions.forEach((at, place) => {
    const away = Math.abs(at - pointer)
    if (away < distance && isShown(plot, place)) [nearest, distance] = [place, away]
  })
  return nearest
}

/**
 * The place nearest to the pointer among those of the marks; in one column of pixels, that of the
 * nearest height.
 *
 * @param spots Marks.
 * @param x Position of the pointer.
 * @param y Position of the pointer.
 * @param horizontal Whether the figures go along the width.
 */
function crowdedPlace(
  spots: readonly Spot[],
  x: number,
  y: number,
  horizontal: boolean,
): number | null {
  let nearest: number | null = null
  let distance = Infinity
  for (const spot of spots) {
    const [across, along] = horizontal ? [spot.y - y, spot.x - x] : [spot.x - x, spot.y - y]
    const away = Math.round(Math.abs(across)) * 10_000 + Math.abs(along)
    if (away < distance) [nearest, distance] = [spot.place, away]
  }
  return nearest
}

/**
 * The series pointed at a place: the bar or the area under the pointer, else the nearest mark.
 *
 * @param scene Drawing.
 * @param place Place on X.
 * @param x Position of the pointer.
 * @param y Position of the pointer.
 */
function seriesAt({ plot, spots }: Scene, place: number, x: number, y: number): number {
  const own = spots.filter((spot) => spot.place === place)
  if (own.length === 0 || plot === null) return -1
  if (plot.stacked && own[0]?.box === undefined) {
    // An area goes from its line down to the next one.
    const over = own.filter((spot) => spot.y <= y).toSorted((a, b) => b.y - a.y)
    if (over[0] !== undefined) return over[0].series
  }
  const away = ({ x: at, y: height, box }: Spot) =>
    box === undefined
      ? Math.abs(height - y)
      : Math.hypot(
          Math.max(box.left - x, 0, x - box.right),
          Math.max(box.top - y, 0, y - box.bottom),
        ) +
        Math.abs(at - x) / 1e6
  return own.reduce((best, spot) => (away(spot) < away(best) ? spot : best)).series
}

/**
 * Writes what the tooltip says of a place.
 *
 * @param plot Drawing.
 * @param reading Place, and series pointed.
 * @param setting Settings and texts.
 */
export function tooltipAt(
  plot: Plot,
  { place, series }: Reading,
  setting: Setting,
): TooltipContent {
  const { model, horizontal, rankOf } = plot
  const { spec, options, format, describe } = setting
  const { trigger, values, sort, total, shares } = options.tooltip
  const figures = model.series.map((_, index) => figureOf(model, index, place))
  const sum = figures.reduce<number>((all, figure) => all + (figure ?? 0), 0)
  const whole = sum > 0 && figures.every((figure) => (figure ?? 0) >= 0)
  const { field = '' } = spec.y[0] ?? {}
  const share = (figure: number | null) =>
    shares && whole && figure !== null ? format((100 * figure) / sum, field, 'share') : ''

  let indexes = [...model.series.keys()]
  if ((trigger === 'mark' || values === 'pointed') && series >= 0) indexes = [series]
  else if (rankOf !== undefined) {
    const rank = (index: number) => rankOf(index, place) ?? Infinity
    indexes.sort((a, b) => (rank(a) === rank(b) ? a - b : rank(a) - rank(b)))
  } else if (sort === 'value') {
    const height = (index: number) => figures[index] ?? -Infinity
    indexes.sort((a, b) => (height(a) === height(b) ? a - b : height(b) - height(a)))
  }
  // The names go down as the stack does.
  else if (spec.stack !== undefined && !horizontal) indexes.reverse()

  let kept = indexes.slice(0, MOST)
  if (series >= 0 && indexes.includes(series) && !kept.includes(series)) {
    kept = [...kept.slice(0, -1), series]
  }
  const { x: dimension } = spec
  return {
    title: textOfX(model, place, (value) => format(value, dimension?.field ?? '', 'tooltip')),
    rows: kept.map((index): Row => {
      const figure = figures[index] ?? null
      const { name = '', field: own = '' } = model.series[index] ?? {}
      const rank = rankOf?.(index, place) ?? null
      return {
        name: rank === null ? name : `${rank}. ${name}`,
        color: colorOf(model, index, setting),
        value: figure === null ? '–' : format(figure, own, 'tooltip'),
        share: share(figure),
        pointed: index === series,
      }
    }),
    total:
      total && indexes.length > 1
        ? // Sums of decimals end with a digit too many: 0.1 + 0.2.
          {
            name: describe({ code: 'total', values: {} }),
            value: format(Number(sum.toPrecision(15)), field, 'tooltip'),
            share: share(sum),
          }
        : null,
    more: indexes.length - kept.length,
  }
}

/**
 * Figure of a series at a place, `null` for a period without data.
 *
 * @param model Figures.
 * @param series Series.
 * @param place Place on X.
 */
function figureOf(model: Model, series: number, place: number): number | null {
  const own = model.series[series]
  return own === undefined || own.empty[place] === true ? null : (own.values[place] ?? null)
}

/**
 * Says a reading in one sentence, for a screen reader.
 *
 * @param told What the tooltip says.
 */
export function sentenceOf({ title, rows, more }: TooltipContent): string {
  const values = rows.map(({ name, value }) => `${name} ${value}`)
  return `${title}: ${[...values, ...(more > 0 ? [`+${more}`] : [])].join(', ')}`
}
