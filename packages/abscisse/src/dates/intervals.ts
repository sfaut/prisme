/**
 * Intervals of dates: a period of the calendar (a month, an ISO week...) or a number of
 * units (10 minutes, 5 years). Both follow one rule, that of `time_bucket` in DuckDB
 * (`docs/reference/SQL-COMPARISON.md`, section 3.24): every interval lasts the same number of units,
 * counted without a break from an origin, 2000-01-01 for months and longer units, 2000-01-03, a
 * Monday, for the others. A period is an interval of one unit.
 *
 * An interval is named after its start, in the shortest neutral form that tells it: `20XX`, `202X`
 * (ISO 8601-2), `2026`, `2026-H1`, `2026-Q1`, `2026-01`, `2026-W05`, `2026-01-04`,
 * `2026-01-04T10`... The order of these names is that of time.
 */

import type { Period, Interval } from '../contracts/spec'
import { dateOf, DAY, dayOf, type Instant, readInstant } from './instant'

/**
 * The periods, from the longest.
 */
export const PERIODS = [
  'century',
  'decade',
  'year',
  'half-year',
  'quarter',
  'month',
  'week',
  'day',
  'hour',
  'minute',
  'second',
  'millisecond',
  'microsecond',
] as const satisfies readonly Period[]

/**
 * Months of the units longer than a week.
 */
const MONTHS: Partial<Record<Period, number>> = {
  century: 1200,
  decade: 120,
  year: 12,
  'half-year': 6,
  quarter: 3,
  month: 1,
}

/**
 * Microseconds of the other units.
 */
const MICROS: Partial<Record<Period, number>> = {
  week: 7 * DAY,
  day: DAY,
  hour: 3_600_000_000,
  minute: 60_000_000,
  second: 1_000_000,
  millisecond: 1000,
  microsecond: 1,
}

/**
 * Months between the year 0 and 2000-01.
 */
const MONTH_ORIGIN = 2000 * 12

/**
 * 2000-01-03, a Monday, in days since 1970-01-01.
 */
const DAY_ORIGIN = dayOf(2000, 1, 3)

/**
 * First and last instants of the calendar read, as intervals beyond them have no name.
 */
const FIRST_MONTH = 12
const LAST_MONTH = 9999 * 12 + 11
const FIRST_DAY = dayOf(1, 1, 1)
const LAST_DAY = dayOf(9999, 12, 31)

/**
 * Intervals of one length: numbers them, and names each one.
 */
export interface Intervals {
  /**
   * Number of the interval of an instant: that of the origin is 0.
   */
  indexOf(instant: Instant): number

  /**
   * Name of an interval.
   */
  nameOf(index: number): string

  /**
   * First instant of an interval; the interval ends where the next one starts.
   */
  startOf(index: number): Instant
}

/**
 * The intervals of a period.
 *
 * @param period A period, or an interval whose origin, if any, is a date.
 */
export function intervalsOf(period: Period | Interval): Intervals {
  const { every, unit, origin } = typeof period === 'string' ? { every: 1, unit: period } : period
  const from = origin === undefined ? null : readInstant(origin)
  const months = MONTHS[unit]
  return months === undefined
    ? intervalsOfTime(every * (MICROS[unit] as number), unit, from)
    : intervalsOfMonths(every * months, unit, from)
}

/**
 * Intervals of a number of months. Of the origin, only the month counts.
 *
 * @param length Months of an interval.
 * @param unit Unit it is given in.
 * @param from Origin, `null` for the default one.
 */
function intervalsOfMonths(length: number, unit: Period, from: Instant | null): Intervals {
  const origin = from === null ? MONTH_ORIGIN : monthOf(from)
  const own = MONTHS[unit] as number
  // An interval that does not start with its unit, a half-year from March, is named by its month.
  const name = origin % own === 0 && length % own === 0 ? unit : 'month'
  const start = (index: number) =>
    Math.min(Math.max(origin + index * length, FIRST_MONTH), LAST_MONTH)
  return {
    indexOf: (instant) => Math.floor((monthOf(instant) - origin) / length),
    nameOf: (index) => nameMonth(start(index), name),
    startOf: (index) => ({
      day: dayOf(Math.floor(start(index) / 12), (start(index) % 12) + 1, 1),
      micros: 0,
    }),
  }
}

/**
 * Intervals of a number of microseconds. The numbers go beyond the whole numbers of JavaScript within
 * three centuries of microseconds, hence `BigInt` below the day.
 *
 * @param length Microseconds of an interval.
 * @param unit Unit it is given in.
 * @param from Origin, `null` for the default one.
 */
function intervalsOfTime(length: number, unit: Period, from: Instant | null): Intervals {
  const origin = from ?? { day: DAY_ORIGIN, micros: 0 }
  const name = nameOfTime(length, unit, origin)
  if (length % DAY === 0 && origin.micros === 0) {
    const days = length / DAY
    const startOf = (index: number) => ({
      day: Math.min(Math.max(origin.day + index * days, FIRST_DAY), LAST_DAY),
      micros: 0,
    })
    return {
      indexOf: (instant) => Math.floor((instant.day - origin.day) / days),
      nameOf: (index) => nameInstant(startOf(index), name),
      startOf,
    }
  }
  const total = (instant: Instant) => BigInt(instant.day) * BigInt(DAY) + BigInt(instant.micros)
  const first = total(origin)
  const size = BigInt(length)
  const startOf = (index: number): Instant => {
    const at = first + BigInt(index) * size
    const day = Number(floorDivide(at, BigInt(DAY)))
    if (day < FIRST_DAY) return { day: FIRST_DAY, micros: 0 }
    return { day, micros: Number(at - BigInt(day) * BigInt(DAY)) }
  }
  return {
    indexOf: (instant) => Number(floorDivide(total(instant) - first, size)),
    nameOf: (index) => nameInstant(startOf(index), name),
    startOf,
  }
}

/**
 * Whole division towards the past, where `BigInt` goes towards 0.
 *
 * @param value Dividend.
 * @param by Divisor, above 0.
 */
function floorDivide(value: bigint, by: bigint): bigint {
  const quotient = value / by
  return value % by < 0n ? quotient - 1n : quotient
}

/**
 * Months between the year 0 and an instant.
 *
 * @param instant Instant.
 */
function monthOf(instant: Instant): number {
  const { year, month } = dateOf(instant.day)
  return year * 12 + month - 1
}

/**
 * The unit whose form names every interval: the one given, or the longest one that divides both the
 * length and the origin.
 *
 * @param length Microseconds of an interval.
 * @param unit Unit given.
 * @param origin Origin of the intervals.
 */
function nameOfTime(length: number, unit: Period, origin: Instant): Period {
  if (unit === 'week' && origin.micros === 0 && (origin.day - DAY_ORIGIN) % 7 === 0) return 'week'
  const finer = PERIODS.slice(PERIODS.indexOf(unit === 'week' ? 'day' : unit))
  return finer.find((one) => fits(length, one) && fits(origin.micros, one)) ?? 'microsecond'
}

/**
 * Whether a duration is a whole number of a unit.
 *
 * @param micros Duration, in microseconds.
 * @param unit Unit.
 */
function fits(micros: number, unit: Period): boolean {
  return micros % (MICROS[unit] as number) === 0
}

/**
 * Writes a number on a fixed number of digits.
 *
 * @param value Number.
 * @param digits Digits.
 */
const pad = (value: number, digits = 2) => String(value).padStart(digits, '0')

/**
 * Name of an interval of months, after its first month.
 *
 * @param months Months since the year 0.
 * @param unit Form of the name.
 */
function nameMonth(months: number, unit: Period): string {
  const year = pad(Math.floor(months / 12), 4)
  const month = months % 12
  switch (unit) {
    case 'century':
      return `${year.slice(0, 2)}XX`
    case 'decade':
      return `${year.slice(0, 3)}X`
    case 'year':
      return year
    case 'half-year':
      return `${year}-H${Math.floor(month / 6) + 1}`
    case 'quarter':
      return `${year}-Q${Math.floor(month / 3) + 1}`
    default:
      return `${year}-${pad(month + 1)}`
  }
}

/**
 * Name of a shorter interval, after its first instant.
 *
 * @param instant First instant.
 * @param unit Form of the name.
 */
function nameInstant(instant: Instant, unit: Period): string {
  if (unit === 'week') {
    const { year, week } = isoWeek(instant.day)
    return `${pad(year, 4)}-W${pad(week)}`
  }
  const { year, month, date } = dateOf(instant.day)
  const seconds = Math.floor(instant.micros / 1_000_000)
  const time = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
  const fraction = pad(instant.micros % 1_000_000, 6)
  const day = `${pad(year, 4)}-${pad(month)}-${pad(date)}`
  const shown = ['day', 'hour', 'minute', 'second'].indexOf(unit)
  if (shown === 0) return day
  const clock = `${day}T${time
    .slice(0, shown < 0 ? 3 : shown)
    .map((one) => pad(one))
    .join(':')}`
  if (shown > 0) return clock
  return `${clock}.${unit === 'millisecond' ? fraction.slice(0, 3) : fraction}`
}

/**
 * ISO week of a day: it starts on Monday, and belongs to the year of its Thursday.
 *
 * @param day Days since 1970-01-01.
 */
export function isoWeek(day: number): { year: number; week: number } {
  const thursday = day - weekdayOf(day) + 4
  const { year } = dateOf(thursday)
  return { year, week: Math.floor((thursday - dayOf(year, 1, 1)) / 7) + 1 }
}

/**
 * Day of the week, 1 for Monday to 7 for Sunday.
 *
 * @param day Days since 1970-01-01, a Thursday.
 */
export function weekdayOf(day: number): number {
  return ((((day + 3) % 7) + 7) % 7) + 1
}
