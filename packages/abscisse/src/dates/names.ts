/**
 * Names of the dates of a chart, read back: the neutral names of the intervals (`intervals.ts`), and the
 * dates as they are written. The axis takes from them where each one stands, and what is written
 * on its two rows: `2026-01` gives `01`, over `2026`.
 */

import type { Period } from '../contracts/spec'
import { dayOf, type Instant, readInstant } from './instant'
import { PERIODS, weekdayOf } from './intervals'

/**
 * A date read from its name.
 */
export interface Named {
  /**
   * Its first instant.
   */
  start: Instant

  /**
   * The unit it is written to.
   */
  unit: Period
}

/**
 * Units of a date by the length of its text, zone left out.
 */
const UNITS: Record<number, Period> = {
  4: 'year',
  7: 'month',
  10: 'day',
  13: 'hour',
  16: 'minute',
  19: 'second',
  23: 'millisecond',
}

/**
 * Reads the name of an interval, or a date. `null` when it is neither.
 *
 * @param name Name.
 */
export function readName(name: string): Named | null {
  const second = name.charCodeAt(5)
  // A date written in digits, the most common by far, needs none of the forms of an interval.
  if (name.length > 13 && second >= 48 && second <= 57) return readDate(name)
  const round = /^(\d\d)(?:XX|(\d)X)$/.exec(name)
  if (round !== null) {
    const [, century, decade] = round
    const year = Number(`${century}${decade ?? '0'}0`)
    // The intervals of the first century start at the year 1, as no year 0 is read.
    const start = { day: dayOf(Math.max(year, 1), 1, 1), micros: 0 }
    return { start, unit: decade === undefined ? 'century' : 'decade' }
  }
  const part = /^(\d{4})-([HQW])(\d\d?)$/.exec(name)
  if (part !== null) return readPart(Number(part[1]), part[2] as string, Number(part[3]))
  const hour = /^\d{4}-\d\d-\d\dT\d\d$/.test(name)
  if (!hour) return readDate(name)
  const start = readInstant(`${name}:00`)
  return start === null ? null : { start, unit: 'hour' }
}

/**
 * Reads a date, and the unit it is written to.
 *
 * @param name Text of the date.
 */
function readDate(name: string): Named | null {
  const start = readInstant(name)
  if (start === null) return null
  if (UNITS[name.length] !== undefined && !/[Z+C]/.test(name)) {
    return { start, unit: UNITS[name.length] as Period }
  }
  const written = name.replace(/ ?(?:Z|UTC|(?<=:\d\d(?:\.\d+)?)[+-]\d\d(?::?\d\d(?::\d\d)?)?)$/, '')
  return { start, unit: UNITS[written.length] ?? 'microsecond' }
}

/**
 * Reads a part of a year: a half-year, a quarter, an ISO week.
 *
 * @param year Year.
 * @param letter Its letter.
 * @param number Its number.
 */
function readPart(year: number, letter: string, number: number): Named | null {
  if (letter === 'W') {
    if (number < 1 || number > 53) return null
    const fourth = dayOf(year, 1, 4)
    const day = fourth - weekdayOf(fourth) + 1 + (number - 1) * 7
    return { start: { day, micros: 0 }, unit: 'week' }
  }
  const [count, unit] = letter === 'H' ? ([2, 'half-year'] as const) : ([4, 'quarter'] as const)
  if (number < 1 || number > count) return null
  return { start: { day: dayOf(year, ((number - 1) * 12) / count + 1, 1), micros: 0 }, unit }
}

/**
 * The finer of two units.
 *
 * @param a Unit.
 * @param b Unit.
 */
export function finer(a: Period, b: Period): Period {
  return PERIODS.indexOf(a) > PERIODS.indexOf(b) ? a : b
}

/**
 * The longer period written under a name: the year of a month, the month of a day, the day of an
 * hour. `''` for a year and longer, which need none.
 *
 * @param name Name of an interval.
 */
export function parentOf(name: string): string {
  if (/^\d{4}-(?:[HQW]\d+|\d\d)$/.test(name)) return name.slice(0, 4)
  if (/^\d{4}-\d\d-\d\d$/.test(name)) return name.slice(0, 7)
  return /^\d{4}-\d\d-\d\dT/.test(name) ? name.slice(0, 10) : ''
}

/**
 * What a name says besides its longer period: `01`, `Q1`, `W05`, `10:20`.
 *
 * @param name Name of an interval.
 */
export function shortOf(name: string): string {
  const short = name.slice(parentOf(name).length).replace(/^[-T]/, '')
  return /T\d\d$/.test(name) ? `${short}:00` : short
}
