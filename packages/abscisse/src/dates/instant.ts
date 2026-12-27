/**
 * Dates read in their text, by the civil calendar of the years 0001 to 9999: a day, then the time
 * of that day. The time zone that may follow is left out, as the date reads: a chart groups the
 * dates as they are written, and never moves a row to another day.
 */

/**
 * An instant of the calendar.
 */
export interface Instant {
  /**
   * Days since 1970-01-01.
   */
  day: number

  /**
   * Microseconds since midnight.
   */
  micros: number
}

/**
 * Microseconds of a day.
 */
export const DAY = 86_400_000_000

/**
 * The forms read: a year, a month, a day, then a time to the minute or finer, and its zone.
 */
const FORM =
  /^(\d{4})(?:-(\d\d)(?:-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d{1,9}))?)?(?: ?(?:Z|UTC|[+-]\d\d(?::?\d\d(?::\d\d)?)?))?)?)?)?$/

/**
 * Days between 1970-01-01 and a date of the calendar, which `Date` only gives from the year 100.
 *
 * @param year Year.
 * @param month Month, from 1.
 * @param day Day, from 1.
 */
export function dayOf(year: number, month: number, day: number): number {
  const date = new Date(0)
  date.setUTCFullYear(year, month - 1, day)
  return date.getTime() / 86_400_000
}

/**
 * The date of a day.
 *
 * @param day Days since 1970-01-01.
 */
export function dateOf(day: number): { year: number; month: number; date: number } {
  const date = new Date(day * 86_400_000)
  return { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1, date: date.getUTCDate() }
}

/**
 * Reads the text of a date. `null` when it is not one, a day that does not exist (`2026-02-30`)
 * included.
 *
 * @param text Text to read.
 */
export function readInstant(text: string): Instant | null {
  const match = FORM.exec(text)
  if (match === null) return null
  const [, year, month = '01', date = '01', hour = '0', minute = '0', second = '0', rest = ''] =
    match
  const day = dayOf(Number(year), Number(month), Number(date))
  const found = dateOf(day)
  const real = found.month === Number(month) && found.date === Number(date) && Number(year) > 0
  if (!real || Number(hour) > 23 || Number(minute) > 59 || Number(second) > 59) return null
  const seconds = Number(hour) * 3600 + Number(minute) * 60 + Number(second)
  return { day, micros: seconds * 1_000_000 + Number(rest.slice(0, 6).padEnd(6, '0')) }
}
