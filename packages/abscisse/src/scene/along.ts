/**
 * Places along the axis of X: points from one edge to the other, bars each in a room of its own.
 */

import type { Value } from '../contracts/data'
import type { CompleteOptions } from '../settings/schema'
import { READABLE } from './abscissa'
import { boundsOf, type NumberScale, scaleNumbers } from './axes'
import { BETWEEN } from './calendar'
import { hasBars, writeX } from './kinds'
import type { Model } from './model'
import { positive } from './ordinate'
import { GAP, type Setting } from './setting'

/**
 * Where the values of X stand.
 */
export interface Along {
  /**
   * Position of each value of X.
   */
  positions: number[]

  /**
   * Room of each value: the smallest one for bars at uneven dates.
   */
  slot: number

  /**
   * Sides of each value of X, for classes: the last one may be narrower.
   */
  sides?: [number, number][]

  /**
   * Position of a place, for numbers and dates.
   */
  scale: NumberScale
}

/**
 * Room left on both sides for the first and the last texts of X, so that they stand under their
 * point: half of the text, or half of its share of the axis when it is cut or put on several
 * lines. Bars already leave half of their own room on each side. A text turned goes down to the left of its point, which takes room there alone.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
export function roomAtEnds(
  model: Model,
  { spec, options, size, format, measure }: Setting,
): { left: number; right: number } {
  const { x, placing } = model
  const { overflow, maxLength } = options.axes.x.labels
  const place = placing.kind === 'dates' ? 'tick' : 'axis'
  const width = (value: Value) => measure(format(value ?? '—', spec.x?.field ?? '', place))
  if (placing.kind === 'classes') {
    const { from, to } = { from: placing.classes[0]?.from, to: placing.classes.at(-1)?.to }
    return { left: width(from ?? null) / 2, right: width(to ?? null) / 2 + 2 }
  }
  const [first, last] = [0, x.length - 1].map((at) =>
    measure(writeX(model, at, (value) => format(value, spec.x?.field ?? '', place))),
  ) as [number, number]
  const own = hasBars(spec) ? size.width / x.length / 2 : 0
  const slot = placing.kind === 'texts' ? size.width / x.length : Infinity
  const whole = overflow === 'thin' || slot < READABLE
  const most = Math.min(whole ? Infinity : slot, size.width / 4)
  if (overflow === 'rotate' && first + BETWEEN > slot) {
    return { left: Math.min(first, maxLength) * Math.SQRT1_2 + 2 - own, right: GAP }
  }
  return {
    left: Math.min(first, most) / 2 - own,
    right: Math.max(0, Math.min(last, most) / 2 - own) + 2,
  }
}

/**
 * Places the points of lines between two positions, the first and the last on the edges.
 *
 * @param model Figures.
 * @param options Settings.
 * @param range First and last positions.
 */
export function placeLines(
  { x, placing }: Model,
  options: CompleteOptions,
  range: readonly [number, number],
): Along {
  const at = 'at' in placing ? placing.at : x.map((_, place) => place)
  const numbers = placing.kind === 'numbers'
  const free = { min: 'auto', max: 'auto', scale: 'linear' } as const
  const settings = numbers ? options.axes.x : free
  const slot = (range[1] - range[0]) / Math.max(1, at.length - 1)
  const middle = (range[0] + range[1]) / 2
  // A value alone stands in the middle, unless the bounds are given.
  if (at.length === 1 && settings.min === 'auto' && settings.max === 'auto') {
    return {
      positions: [middle],
      slot,
      scale: { at: () => middle, valueAt: () => at[0] as number, ticks: () => [at[0] as number] },
    }
  }
  const drawn = settings.scale === 'log' ? positive(at) : at
  const scale = scaleNumbers(boundsOf(drawn), settings, range, 0, 'options.axes.x')
  return { positions: at.map((place) => scale.at(place)), slot, scale }
}

/**
 * Places bars between two positions. Names and numbers stand side by side, at equal distances: a
 * bar shows a category. Dates stand where they fall, so that a day without data keeps its room.
 *
 * @param model Figures.
 * @param range First and last positions.
 */
export function placeBars({ x, placing }: Model, range: readonly [number, number]): Along {
  const at = placing.kind === 'dates' ? placing.at : x.map((_, place) => place)
  let gap = Infinity
  at.forEach((place, index) => {
    if (index > 0) gap = Math.min(gap, place - (at[index - 1] as number))
  })
  if (!Number.isFinite(gap)) gap = 1
  const [first = 0, last = first] = [at[0], at.at(-1)]
  const length = last - first + gap
  const ratio = (range[1] - range[0]) / length
  const scale = {
    at: (place: number) => range[0] + (place - first + gap / 2) * ratio,
    valueAt: (position: number) => first - gap / 2 + (position - range[0]) / ratio,
    ticks: () => at.slice(0, 1),
  }
  return { positions: at.map(scale.at), slot: gap * ratio, scale }
}
