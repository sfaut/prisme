/**
 * Scales of numbers: their bounds, on round values unless they are given, and the values written
 * along the axis. Both axes use them, that of the figures and that of X when it holds numbers.
 */

import { given } from '../settings/words'
import { scaleLinear, scaleLog } from 'd3-scale'

import type { CompleteOptions } from '../settings/schema'
import { refused } from '../settings/rules'

/**
 * The room of the figures, in pixels.
 */
export interface Frame {
  left: number
  right: number
  top: number
  bottom: number
}

/**
 * A scale of numbers.
 */
export interface NumberScale {
  /**
   * Position of a value.
   */
  at(value: number): number

  /**
   * Value at a position.
   */
  valueAt(position: number): number

  /**
   * Round values to write, about as many as asked.
   */
  ticks(count: number): number[]
}

/**
 * Settings of an axis.
 */
export type AxisSettings = CompleteOptions['axes']['x']

/**
 * Lowest and highest of some values, `null` without any.
 *
 * @param values Values.
 */
export function boundsOf(values: Iterable<number | null>): readonly [number, number] | null {
  let lowest = Infinity
  let highest = -Infinity
  for (const value of values) {
    if (value === null) continue
    if (value < lowest) lowest = value
    if (value > highest) highest = value
  }
  return lowest > highest ? null : [lowest, highest]
}

/**
 * Scale of numbers over a range of positions.
 *
 * @param bounds Lowest and highest values of the data.
 * @param settings Settings of the axis: bounds given, linear or logarithmic.
 * @param range Positions of the lowest and of the highest values.
 * @param round Number of values to round the bounds for, 0 to keep them as they are.
 * @param path Name of the axis, for the errors.
 * @throws ChartError When the bounds given leave no room.
 */
export function scaleNumbers(
  bounds: readonly [number, number] | null,
  settings: Pick<AxisSettings, 'min' | 'max' | 'scale'>,
  range: readonly [number, number],
  round: number,
  path: string,
): NumberScale {
  const { scale } = settings
  const [min, max] = [given(settings.min), given(settings.max)]
  const log = scale === 'log'
  if (log && min !== null && min <= 0) throw refused(`${path}.min`, min, 'a number above 0')
  if (log && max !== null && max <= 0) throw refused(`${path}.max`, max, 'a number above 0')
  if (min !== null && max !== null && min >= max) {
    throw refused(`${path}.max`, max, `a number above ${min}, the lowest`)
  }
  let [low, high] = bounds ?? (log ? [1, 10] : [0, 1])
  if (low === high) [low, high] = spread(low, log)
  const make = log ? scaleLog : scaleLinear
  const rounded = make([low, high], [...range])
  if (round > 0) rounded.nice(round)
  const [from = low, to = high] = rounded.domain()
  const first = min ?? (max !== null && from >= max ? spread(max, log)[0] : from)
  const last = max ?? (to <= first ? spread(first, log)[1] : to)
  const settled = rounded.domain([first, last])
  const at = (value: number) => settled(value)
  return {
    at,
    valueAt: (position) => settled.invert(position),
    ticks: (count) => {
      const ticks = log ? ticksOfLog(first, last, count) : settled.ticks(count)
      return withBounds(ticks, [min, max], at)
    },
  }
}

/**
 * Writes the bounds given among the values of an axis, which must tell where it starts and ends.
 * The values closer to a bound than to one another make room for it.
 *
 * @param ticks Values, in order.
 * @param bounds Lowest and highest values given, `null` for those read in the data.
 * @param at Position of a value.
 */
export function withBounds(
  ticks: readonly number[],
  bounds: readonly [number | null, number | null],
  at: (value: number) => number,
): number[] {
  const away = (a: number, b: number) => Math.abs(at(a) - at(b))
  const steps = ticks.slice(1).map((tick, index) => away(tick, ticks[index] as number))
  const step = Math.min(...steps) - 0.01
  const known = bounds.filter((bound) => bound !== null)
  const free = ticks.filter((tick) => known.every((bound) => away(tick, bound) >= step))
  return [...free, ...known].toSorted((a, b) => a - b)
}

/**
 * Bounds around a value alone: 0 on one side when it can be.
 *
 * @param value Value.
 * @param log Whether the scale is logarithmic.
 */
function spread(value: number, log: boolean): [number, number] {
  if (log) return [value / 10, value * 10]
  if (value === 0) return [0, 1]
  return value > 0 ? [0, value] : [value, 0]
}

/**
 * Values written along a logarithmic axis: the powers of ten, with 2 and 5 between them when there
 * is room. An axis shorter than a power of ten has the values of a linear one.
 *
 * @param low Lowest value.
 * @param high Highest value.
 * @param count Number of values wanted.
 */
function ticksOfLog(low: number, high: number, count: number): number[] {
  const [first, last] = [Math.floor(Math.log10(low)), Math.ceil(Math.log10(high))]
  const powers = Array.from({ length: last - first + 1 }, (_, index) => first + index)
  const every = Math.max(1, Math.ceil(powers.length / Math.max(1, count)))
  const steps = every === 1 && powers.length * 3 <= count * 2 ? [1, 2, 5] : [1]
  const ticks = powers
    .filter((power) => power % every === 0)
    .flatMap((power) => steps.map((step) => Number(`${step}e${power}`)))
    .filter((tick) => tick >= low && tick <= high)
  return ticks.length > 1 ? ticks : scaleLinear([low, high], [0, 1]).ticks(count)
}
