/**
 * Drawing of the bars: side by side or stacked, upright or horizontal. Both directions share one
 * computation, in two coordinates: `across` the bars, and `along` their length. The bars of a
 * series make one path, so that thousands of them stay light.
 */

import type { Ends } from '../../dates/coverage'
import type { CompleteOptions } from '../../settings/schema'
import type { Along } from '../along'
import type { NumberScale } from '../axes'
import type { Model } from '../model'
import { paint } from '../paint'
import { type Grid, gridOf } from '../grid'
import type { Shape, Spot } from '../shapes'
import type { Layer } from '../stack'

/**
 * Share of its room that a bar takes, or a group of bars.
 */
const FILLED = 0.7

/**
 * Room under which bars touch: a gap thinner than a pixel would only blur them.
 */
const TOUCHING = 4

/**
 * What the bars are drawn from.
 */
export interface BarsInput {
  model: Model
  layers: readonly Layer[]
  along: Along
  scale: NumberScale

  /**
   * Positions between which the bars stay, the lower one first.
   */
  limits: readonly [number, number]

  /**
   * Share of the first and of the last intervals that the data cover: their bars are as narrow.
   */
  ends: Ends
  stacked: boolean

  /**
   * Whether the bars touch, as those of a histogram do.
   */
  touching?: boolean

  /**
   * Whether the bars lie, their length along the width of the drawing.
   */
  horizontal: boolean
  options: CompleteOptions

  /**
   * Size of a pixel of the screen. Default: 1.
   */
  pixel?: number
}

/**
 * A bar to draw.
 */
interface Bar {
  series: number
  place: number

  /**
   * Its sides, across.
   */
  from: number
  to: number

  /**
   * Where it starts and ends, along its length.
   */
  base: number
  end: number

  /**
   * Whether its end is that of the figure, neither cut nor under another one.
   */
  free: boolean

  /**
   * Order of the drawing, for bars that cover one another.
   */
  rank: number
}

/**
 * Whether bars are too many for each one to have a pixel.
 *
 * @param slot Room of each value of X.
 * @param lanes Number of bars side by side in it.
 */
function isTight(slot: number, lanes: number): boolean {
  return slot / lanes < 1
}

/**
 * Whether some bars cover others for want of room.
 *
 * @param along Places along X.
 * @param lanes Number of bars side by side at each place.
 */
export function losesBars({ positions, slot }: Along, lanes: number): boolean {
  if (!isTight(slot, lanes)) return false
  return lanes > 1 || new Set(positions.map(Math.floor)).size < positions.length
}

/**
 * Draws the bars, and gives the place of each one.
 *
 * @param input Figures placed, and settings.
 */
export function drawBars(input: BarsInput): { shapes: Shape[]; spots: Spot[] } {
  const { model, options, horizontal, stacked, along } = input
  const lanes = stacked ? 1 : model.series.length
  const bars = isTight(along.slot, lanes) ? coveredBars(input) : barsOf(input, lanes)
  const traces = new Map<number, string[]>()
  for (const bar of bars) {
    const key = bar.rank * model.series.length + bar.series
    const trace = traces.get(key) ?? []
    trace.push(traceBar(bar, options.bar.cornerRadius, horizontal))
    traces.set(key, trace)
  }
  const shapes = [...traces.entries()]
    .toSorted(([a], [b]) => a - b)
    .map(([key, trace]): Shape => {
      const { color, name } = model.series[key % model.series.length] as Model['series'][number]
      const fill = paint(options, color, name)
      return { name: 'path', attributes: { d: trace.join(''), fill } }
    })
  const spots = bars
    .filter(({ series, place }) => model.series[series]?.values[place] !== null)
    .map((bar) => spotOf(bar, horizontal))
  return { shapes: shapes.filter(({ attributes }) => attributes.d !== ''), spots }
}

/**
 * The bars, each with its room.
 *
 * Their sides that face another bar stand on the pixels of the screen: between two of them, a thin
 * space would look wider here than there.
 *
 * @param input Figures placed, and settings.
 * @param lanes Number of bars side by side at each place.
 */
function barsOf(input: BarsInput, lanes: number): Bar[] {
  const { layers, along, ends, stacked, options, touching = false, pixel } = input
  const grid = gridOf(pixel)
  const { positions, slot, sides } = along
  const hair = slot < TOUCHING ? 0 : grid.line(1)
  const room = slot < TOUCHING ? slot : touching ? slot - hair : slot * FILLED
  const gap = room / lanes >= 6 ? grid.line(2) : room / lanes >= 3 ? grid.line(1) : 0
  const most = touching ? Infinity : options.bar.maxWidth
  const free = Math.min(most, (room - (lanes - 1) * gap) / lanes)
  const width = free < LEAST ? free : grid.down(free)
  const snap = free < LEAST ? (value: number) => value : grid.near
  const total = lanes * width + (lanes - 1) * gap
  const outer = stacked ? outermost(layers, positions.length) : null
  const bars: Bar[] = []
  layers.forEach((_, series) => {
    const lane = stacked ? 0 : series
    positions.forEach((position, place) => {
      // The whole group keeps to the time covered, its bars beside one another.
      const share = Math.min(1, Math.max(partOf(place, input), leastOf(width) / width))
      const skip = place === 0 && ends.first < 1 ? total * (1 - share) : 0
      const from = snap(position - total / 2 + skip) + lane * (width + gap) * share
      const [start, end] =
        sides?.[place] ??
        (touching ? [position - slot / 2 + skip, position - slot / 2 + skip + slot * share] : [])
      const bar =
        start === undefined || end === undefined
          ? barAt(input, series, place, from, from + width * share)
          : end - start <= hair
            ? null
            : barAt(input, series, place, snap(start), snap(end) - hair)
      if (bar === null) return
      const inner = outer !== null && !outer(series, place)
      bars.push(stacked ? stackBar(bar, inner && width >= LEAST, grid, input) : bar)
    })
  })
  return bars
}

/**
 * Least width of a bar that stands on whole pixels, parted from the next one of its stack: thinner,
 * the pixels would weigh more than the figures.
 */
const LEAST = 3

/**
 * Least width of a bar of an interval covered in part: a day out of a quarter must still be seen.
 *
 * @param width Width of the other bars.
 */
function leastOf(width: number): number {
  return Math.min(width, LEAST)
}

/**
 * Share of the width of a bar that its interval covers.
 *
 * @param place Place on X.
 * @param input Intervals covered in part.
 */
function partOf(place: number, { ends, along }: BarsInput): number {
  const first = place === 0 ? ends.first : 1
  const last = place === along.positions.length - 1 ? ends.last : 1
  return Math.max(0, first + last - 1)
}

/**
 * A bar between two sides, cut at the bounds of the axis; `null` without a figure. A logarithmic
 * axis has no 0: the bars start at its lowest value, and a figure of 0 or below has none.
 *
 * @param input Figures placed.
 * @param series Series.
 * @param place Place on X.
 * @param from First side.
 * @param to Second side.
 */
function barAt(
  { layers, scale, limits, horizontal, options }: BarsInput,
  series: number,
  place: number,
  from: number,
  to: number,
): Bar | null {
  const layer = layers[series] as Layer
  const top = layer.top[place] ?? null
  const log = options.axes.y.scale === 'log'
  if (top === null || (log && top <= 0)) return null
  const start = horizontal ? limits[0] : limits[1]
  const within = (value: number) =>
    log && value <= 0 ? start : Math.max(limits[0], Math.min(limits[1], scale.at(value)))
  const [base, end] = [within(layer.base[place] ?? 0), within(top)]
  const free = Math.abs(end - scale.at(top)) < 0.01
  return { series, place, from, to, base, end, free, rank: 0 }
}

/**
 * Tells the last bar of each stack, above 0 and below it.
 *
 * @param layers Figures added up.
 * @param count Number of places.
 */
function outermost(
  layers: readonly Layer[],
  count: number,
): (series: number, place: number) => boolean {
  const above = Array.from({ length: count }, () => -1)
  const below = Array.from({ length: count }, () => -1)
  layers.forEach(({ base, top }, series) => {
    top.forEach((end, place) => {
      const size = (end ?? 0) - (base[place] ?? 0)
      if (size > 0) above[place] = series
      if (size < 0) below[place] = series
    })
  })
  return (series, place) => above[place] === series || below[place] === series
}

/**
 * Puts a bar of a stack on the pixels of the screen, and parts it from the next one by a line of
 * the background, the same everywhere. A bar too short for that line has none, or it would hide a
 * small figure.
 *
 * @param bar Bar.
 * @param parted Whether another bar follows it.
 * @param grid Pixels of the screen.
 * @param input Bounds of the figures, which are kept.
 */
function stackBar(bar: Bar, parted: boolean, grid: Grid, { limits }: BarsInput): Bar {
  const snap = (value: number) => (limits.includes(value) ? value : grid.near(value))
  const [base, end] = [snap(bar.base), snap(bar.end)]
  const line = grid.line(1)
  // Less than half a pixel: the bar keeps its own height, which is hardly seen.
  if (base === end) return { ...bar, free: bar.free && !parted }
  if (!parted || Math.abs(end - base) < 2 * line - 1e-6) return { ...bar, base, end }
  return { ...bar, base, end: end - Math.sign(end - base) * line, free: false }
}

/**
 * The bars that share the same pixels, one per column: the highest and the lowest are kept, and the
 * longest are drawn first, under the others.
 *
 * @param input Figures placed, and settings.
 */
function coveredBars(input: BarsInput): Bar[] {
  const { layers, stacked, along } = input
  const { positions, slot } = along
  const bars: Bar[] = []
  let start = 0
  while (start < positions.length) {
    const position = positions[start] as number
    const column = Math.floor(position)
    let end = start + 1
    if (slot < 1)
      while (end < positions.length && Math.floor(positions[end] as number) === column) end += 1
    const [from, to] = slot < 1 ? [column, column + 1] : [position - slot / 2, position + slot / 2]
    const extremes = stacked ? [extremesOf(layers, start, end)] : []
    const own = layers.flatMap((layer, series) => {
      const [highest, lowest] = extremes[0] ?? extremesOf([layer], start, end)
      const places = highest === lowest ? [highest] : [highest, lowest]
      return places.flatMap((place) => {
        const size = (layer.top[place] ?? 0) - (layer.base[place] ?? 0)
        // Of two places, one gives what goes up and the other what goes down.
        if (places.length > 1 && (place === highest ? size < 0 : size >= 0)) return []
        return barAt(input, series, place, from, to) ?? []
      })
    })
    if (stacked) bars.push(...own)
    else {
      const length = (bar: Bar) => Math.abs(bar.end - bar.base)
      const sorted = own.toSorted((a, b) => length(b) - length(a))
      bars.push(...sorted.map((bar, rank) => ({ ...bar, rank })))
    }
    start = end
  }
  return bars
}

/**
 * Places of the highest and of the lowest ends among some places.
 *
 * @param layers Figures.
 * @param start First place.
 * @param end Place after the last one.
 */
function extremesOf(
  layers: readonly Layer[],
  start: number,
  end: number,
): readonly [number, number] {
  let [highest, lowest] = [start, start]
  let [most, least] = [-Infinity, Infinity]
  for (const { top } of layers) {
    for (let place = start; place < end; place += 1) {
      const value = top[place] ?? null
      if (value === null) continue
      if (value > most) [most, highest] = [value, place]
      if (value < least) [least, lowest] = [value, place]
    }
  }
  return [highest, lowest]
}

/**
 * Trace of a bar, empty without a length. Its corners are rounded at its end alone: it starts flat
 * where the axis does.
 *
 * @param bar Bar.
 * @param radius Radius of the corners.
 * @param horizontal Whether the bars lie.
 */
function traceBar({ from, to, base, end, free }: Bar, radius: number, horizontal: boolean): string {
  const size = end - base
  if (Math.abs(size) < 0.01) return ''
  const corner = free ? Math.min(radius, (to - from) / 2, Math.abs(size)) : 0
  const at = (across: number, along: number) => {
    const [a, b] = [across, along].map((value) => Math.round(value * 100) / 100)
    return horizontal ? `${b},${a}` : `${a},${b}`
  }
  const before = end - Math.sign(size) * corner
  const tip =
    corner === 0
      ? `L${at(from, end)}L${at(to, end)}`
      : `L${at(from, before)}Q${at(from, end)} ${at(from + corner, end)}` +
        `L${at(to - corner, end)}Q${at(to, end)} ${at(to, before)}`
  return `M${at(from, base)}${tip}L${at(to, base)}Z`
}

/**
 * Where a click finds a bar: at its end, and anywhere on it.
 *
 * @param bar Bar.
 * @param horizontal Whether the bars lie.
 */
function spotOf({ series, place, from, to, base, end }: Bar, horizontal: boolean): Spot {
  const middle = (from + to) / 2
  const [low, high] = [Math.min(base, end), Math.max(base, end)]
  return horizontal
    ? { x: end, y: middle, place, series, box: { left: low, right: high, top: from, bottom: to } }
    : { x: middle, y: end, place, series, box: { left: from, right: to, top: low, bottom: high } }
}
