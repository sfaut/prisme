/**
 * Parts of a date, all years together: every March in one point.
 */

import type { DatePart } from '../contracts/spec'
import { dateOf, type Instant } from './instant'
import { isoWeek, weekdayOf } from './intervals'

/**
 * The parts, from the longest.
 */
export const PARTS = [
  'quarter',
  'month',
  'week',
  'day-of-month',
  'day-of-week',
  'hour',
  'minute',
  'second',
] as const satisfies readonly DatePart[]

/**
 * First and last values of each part. The week 53, which few years have, only shows with a row.
 */
const RANGES: Record<DatePart, readonly [number, number]> = {
  quarter: [1, 4],
  month: [1, 12],
  week: [1, 52],
  'day-of-month': [1, 31],
  'day-of-week': [1, 7],
  hour: [0, 23],
  minute: [0, 59],
  second: [0, 59],
}

/**
 * Value of a part of a date: 1 for January, for Monday, for the first quarter, 0 for midnight.
 *
 * @param instant Date.
 * @param part Part to read.
 */
export function partOf(instant: Instant, part: DatePart): number {
  const seconds = Math.floor(instant.micros / 1_000_000)
  switch (part) {
    case 'quarter':
      return Math.ceil(dateOf(instant.day).month / 3)
    case 'month':
      return dateOf(instant.day).month
    case 'week':
      return isoWeek(instant.day).week
    case 'day-of-month':
      return dateOf(instant.day).date
    case 'day-of-week':
      return weekdayOf(instant.day)
    case 'hour':
      return Math.floor(seconds / 3600)
    case 'minute':
      return Math.floor(seconds / 60) % 60
    case 'second':
      return seconds % 60
  }
}

/**
 * Every value of a part, in order.
 *
 * @param part Part of a date.
 */
export function valuesOfPart(part: DatePart): number[] {
  const [first, last] = RANGES[part]
  return Array.from({ length: last - first + 1 }, (_, index) => first + index)
}
