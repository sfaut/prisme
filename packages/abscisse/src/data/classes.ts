/**
 * Classes of numbers, for a histogram: a width given, or a number of classes, which gives the
 * smallest round width, 1, 2 or 5 and their powers of ten, that makes no more of them. Between two
 * bounds, the number asked is the number made. A class holds its lower bound and leaves its upper
 * one to the next; the last one, when a highest value is given, holds it, and ends there even if it
 * is narrower.
 */

import type { NumberClass } from '../contracts/data'
import type { Bins } from '../contracts/spec'
import { refused } from '../settings/rules'

/**
 * Number of classes without a setting.
 */
export const CLASSES = 20

/**
 * Digits kept beyond the first one of a width, when a bound is written that a division gives: 33.33
 * for a third of 100.
 */
const DIGITS = 3

/**
 * Classes numbered from 0, that of their origin.
 */
export interface Classing {
  /**
   * Number of the class of a number within the bounds.
   */
  indexOf(value: number): number

  /**
   * Bounds of a class.
   */
  classOf(index: number): NumberClass

  /**
   * First and last classes of the bounds given, `null` without them.
   */
  first: number | null
  last: number | null
}

/**
 * Settles the classes of some numbers.
 *
 * @param numbers Numbers of the data.
 * @param bins Classes asked.
 * @throws ChartError When the bounds given leave no room.
 */
export function classingOf(numbers: Iterable<number>, bins: Bins): Classing {
  const { width, count = CLASSES, min, max } = bins
  if (min !== undefined && max !== undefined && min >= max) {
    throw refused('spec.x.bins.max', max, `a number above ${min}, the lowest`)
  }
  if (width !== undefined) return byWidth(width, bins)
  if (min === undefined || max === undefined) return byWidth(roundWidth(numbers, count, bins), bins)
  const step = (max - min) / count
  const digits = Math.min(100, Math.max(0, DIGITS - Math.floor(Math.log10(step))))
  return classingFrom(
    (value) => ((value - min) * count) / (max - min),
    (index) => Number((min + ((max - min) * index) / count).toFixed(digits)) + 0,
    bins,
  )
}

/**
 * Classes of one width.
 *
 * @param width Width.
 * @param bins Bounds.
 */
function byWidth(width: number, bins: Bins): Classing {
  const origin = bins.min ?? 0
  return classingFrom(
    (value) => (value - origin) / width,
    // The edges are those that are written: 0.3, where 3 times 0.1 gives a digit too many.
    (index) => Number((origin + index * width).toPrecision(15)) + 0,
    bins,
  )
}

/**
 * Classes from the place of a number, counted in classes, and the start of each one.
 *
 * @param placeOf Place of a number.
 * @param startOf Start of a class.
 * @param bins Bounds.
 */
function classingFrom(
  placeOf: (value: number) => number,
  startOf: (index: number) => number,
  { min, max }: Bins,
): Classing {
  // 0.3 falls into the class that starts at 0.3, not a hair before it.
  const place = (value: number) => Number(placeOf(value).toPrecision(15))
  const last = max === undefined ? null : Math.ceil(place(max)) - 1
  return {
    indexOf: (value) => Math.min(Math.floor(place(value)), last ?? Infinity) + 0,
    classOf: (index) => ({
      from: startOf(index),
      to: index === last ? (max as number) : startOf(index + 1),
    }),
    first: min === undefined ? null : 0,
    last,
  }
}

/**
 * The round width that a number of classes gives: 1 without two numbers apart, never a fraction
 * between whole numbers, and two classes at least for numbers on both sides of 0.
 *
 * @param numbers Numbers of the data.
 * @param count Most classes.
 * @param bins Bounds.
 */
function roundWidth(numbers: Iterable<number>, count: number, bins: Bins): number {
  let [lowest, highest, whole] = [Infinity, -Infinity, true]
  for (const number of numbers) {
    lowest = Math.min(lowest, number)
    highest = Math.max(highest, number)
    whole &&= Number.isInteger(number)
  }
  if (lowest > highest) return 1
  const [low, high] = [bins.min ?? lowest, bins.max ?? highest]
  if (low >= high) return 1
  const power = Math.floor(Math.log10((high - low) / count)) - 1
  const first = whole ? Math.max(0, power) : power
  const widths = [0, 1, 2, 3].flatMap((more) =>
    [1, 2, 5].map((digit) => Number(`${digit}e${first + more}`)),
  )
  const fits = (width: number) => {
    const { indexOf } = byWidth(width, bins)
    return indexOf(high) - indexOf(low) + 1 <= count
  }
  return widths.find(fits) ?? (widths.at(-1) as number)
}
