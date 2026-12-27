/**
 * Units of time of the Pivoteur, and free slices of dates, a number of units (`15 minute`). Apart
 * from the words of the menus (`precisions.ts`): the Worker of the engine reads them too, and takes
 * no text of the interface with it.
 */

import type { DatePrecision } from '@/api/generated/DatePrecision'

/**
 * Units of time, from the longest: the periods of the calendar, and the units of a free slice.
 */
export const DATE_UNITS = [
  'century',
  'decade',
  'year',
  'half',
  'quarter',
  'month',
  'week',
  'date',
  'hour',
  'minute',
  'second',
  'millisecond',
  'microsecond',
] as const

/**
 * Unit of time.
 */
export type DateUnit = (typeof DATE_UNITS)[number]

/**
 * Free slice: a number of units of time.
 */
export interface DateSlice {
  /**
   * Number of units, 1 at least.
   */
  every: number
  /**
   * Unit.
   */
  unit: DateUnit
}

/**
 * Reads a precision that is a free slice.
 *
 * @param precision Precision.
 * @returns The slice, `null` for another precision.
 */
export function readSlice(precision: DatePrecision): DateSlice | null {
  const [every, unit] = precision.split(' ')
  return unit === undefined ? null : { every: Number(every), unit: unit as DateUnit }
}

/**
 * Precision of a free slice.
 *
 * @param slice Slice.
 */
export function sliceOf({ every, unit }: DateSlice): DatePrecision {
  return `${every} ${unit}`
}

/**
 * Days of the calendar the dates go through, from the year 1 to the year 9999, and duration of
 * each unit, in days: no slice lasts longer than the calendar.
 */
const CALENDAR_DAYS = 3_652_059
const UNIT_DAYS: Record<DateUnit, number> = {
  century: 36_525,
  decade: 3_652.5,
  year: 365.25,
  half: 182.625,
  quarter: 91.3125,
  month: 30.4375,
  week: 7,
  date: 1,
  hour: 1 / 24,
  minute: 1 / 1440,
  second: 1 / 86_400,
  millisecond: 1 / 86_400_000,
  microsecond: 1 / 86_400_000_000,
}

/**
 * Largest number of units a free slice offers: a million at most, and never beyond the calendar.
 *
 * @param unit Unit.
 */
export function largestSlice(unit: DateUnit): number {
  return Math.min(1_000_000, Math.floor(CALENDAR_DAYS / UNIT_DAYS[unit]))
}
