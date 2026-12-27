/**
 * How much of the first and of the last intervals the data cover: a month whose sales stop on the
 * 12th must not read as a fall.
 */

import type { Period, Interval } from '../contracts/spec'
import { DAY, type Instant } from './instant'
import { readName } from './names'
import { PERIODS, intervalsOf } from './intervals'

/**
 * Share of an interval from which it counts as whole: the last hours of a month change nothing.
 */
const ENOUGH = 0.98

/**
 * What a date stands for at least, by the unit of the intervals, in microseconds: a sale at 9:30 says
 * that its whole day is covered, when the intervals are days or longer.
 */
const GRAINS: Partial<Record<Period, number>> = { hour: 60_000_000, minute: 1_000_000 }

/**
 * Shares of the first and of the last intervals that the data cover, 1 for a whole one.
 */
export interface Ends {
  first: number
  last: number
}

/**
 * Both intervals whole.
 */
export const WHOLE: Ends = { first: 1, last: 1 }

/**
 * Tells how much of the first and of the last intervals the data cover.
 *
 * @param names Names of the first and of the last intervals drawn.
 * @param period How the dates are cut.
 * @param extent First and last dates of the data.
 */
export function partialEnds(
  names: readonly [string, string],
  period: Period | Interval,
  extent: { from: string; to: string },
): Ends {
  const intervals = intervalsOf(period)
  const unit = typeof period === 'string' ? period : period.unit
  const long = PERIODS.indexOf(unit) <= PERIODS.indexOf('day')
  const grain = long ? DAY : GRAINS[unit]
  const [from, to] = [readName(extent.from), readName(extent.to)]
  const [first, last] = names.map((name) => readName(name))
  if (!from || !to || !first || !last || grain === undefined) return WHOLE

  const start = Math.floor(microsOf(from.start) / grain) * grain
  // A date written to the month covers its month whole.
  const whole = intervalsOf(to.unit)
  const written = microsOf(whole.startOf(whole.indexOf(to.start) + 1))
  const end = Math.max(written, (Math.floor(microsOf(to.start) / grain) + 1) * grain)
  const share = (index: number) => {
    const [a, z] = [microsOf(intervals.startOf(index)), microsOf(intervals.startOf(index + 1))]
    return [(z - Math.max(a, start)) / (z - a), (Math.min(z, end) - a) / (z - a)] as const
  }
  const settle = (part: number) => (part < ENOUGH ? part : 1)
  return {
    first: settle(share(intervals.indexOf(first.start))[0]),
    last: settle(share(intervals.indexOf(last.start))[1]),
  }
}

/**
 * Microseconds since 1970-01-01, exact for a day at any year.
 *
 * @param instant Instant.
 */
export function microsOf({ day, micros }: Instant): number {
  return day * DAY + micros
}
