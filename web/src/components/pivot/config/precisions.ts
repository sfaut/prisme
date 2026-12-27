/**
 * Precisions of the dates of the Pivoteur, what a level or a measure keeps of them: a period of the
 * calendar, a free slice (a number of units, `15 minute`), or a part of the date whatever its year
 * (the month, the day of the week). Which ones a column can take, and how each one reads.
 */

import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import { i18n } from '@/i18n'

const t = i18n.global.t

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
 * Parts of a date, from the longest.
 */
export const DATE_PARTS = [
  'part_quarter',
  'part_month',
  'part_week',
  'part_monthday',
  'part_weekday',
  'part_hour',
  'part_minute',
  'part_second',
] as const

/**
 * Part of a date, whatever its year.
 */
export type DatePart = (typeof DATE_PARTS)[number]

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
 * Key of a choice of precision in the menu of a level: its icon and its label. A date and a
 * level of its own dates (`none`) are both `date`, an instant of its own `timestamp`.
 */
export type PrecisionKey = DateUnit | 'timestamp'

/**
 * Precision a level can take.
 */
export interface PrecisionChoice {
  /**
   * What the level keeps of the dates of its column.
   */
  precision: DatePrecision
  /**
   * Key of the choice, that of its icon.
   */
  key: PrecisionKey
  /**
   * Label of the choice, in the language of the interface.
   */
  label: string
}

/**
 * Label of each choice of precision.
 */
const LABELS: Record<PrecisionKey, () => string> = {
  century: () => t('pivot.precision.century'),
  decade: () => t('pivot.precision.decade'),
  year: () => t('pivot.precision.year'),
  half: () => t('pivot.precision.half'),
  quarter: () => t('pivot.precision.quarter'),
  month: () => t('pivot.precision.month'),
  week: () => t('pivot.precision.week'),
  date: () => t('pivot.precision.date'),
  timestamp: () => t('pivot.precision.timestamp'),
  hour: () => t('pivot.precision.hour'),
  minute: () => t('pivot.precision.minute'),
  second: () => t('pivot.precision.second'),
  millisecond: () => t('pivot.precision.millisecond'),
  microsecond: () => t('pivot.precision.microsecond'),
}

/**
 * Label of a precision of the time in the name of an element: its unit, by its SI symbol. The
 * menus write its whole form, `Horodatage (hh:mm:ss.µs)`.
 */
const SHORT_LABELS: Partial<Record<DateUnit, () => string>> = {
  hour: () => t('pivot.precision.short.hour'),
  minute: () => t('pivot.precision.short.minute'),
  second: () => t('pivot.precision.short.second'),
  millisecond: () => t('pivot.precision.short.millisecond'),
  microsecond: () => t('pivot.precision.short.microsecond'),
}

/**
 * Label of each part of a date.
 */
const PART_LABELS: Record<DatePart, () => string> = {
  part_quarter: () => t('pivot.part.quarter'),
  part_month: () => t('pivot.part.month'),
  part_week: () => t('pivot.part.week'),
  part_monthday: () => t('pivot.part.monthday'),
  part_weekday: () => t('pivot.part.weekday'),
  part_hour: () => t('pivot.part.hour'),
  part_minute: () => t('pivot.part.minute'),
  part_second: () => t('pivot.part.second'),
}

/**
 * Name of each unit, singular or plural, after its number.
 */
const UNIT_NAMES: Record<DateUnit, (count: number) => string> = {
  century: (count) => t('pivot.unit.century', { count }, count),
  decade: (count) => t('pivot.unit.decade', { count }, count),
  year: (count) => t('pivot.unit.year', { count }, count),
  half: (count) => t('pivot.unit.half', { count }, count),
  quarter: (count) => t('pivot.unit.quarter', { count }, count),
  month: (count) => t('pivot.unit.month', { count }, count),
  week: (count) => t('pivot.unit.week', { count }, count),
  date: (count) => t('pivot.unit.date', { count }, count),
  hour: (count) => t('pivot.unit.hour', { count }, count),
  minute: (count) => t('pivot.unit.minute', { count }, count),
  second: (count) => t('pivot.unit.second', { count }, count),
  millisecond: (count) => t('pivot.unit.millisecond', { count }, count),
  microsecond: (count) => t('pivot.unit.microsecond', { count }, count),
}

/**
 * Units of the time of the day, which only an instant gives.
 */
const TIME_UNITS: readonly DateUnit[] = ['hour', 'minute', 'second', 'millisecond', 'microsecond']

/**
 * Parts of the time of the day, which only an instant gives.
 */
const TIME_PARTS: readonly DatePart[] = ['part_hour', 'part_minute', 'part_second']

/**
 * Precisions a level of this family can take, from the coarsest to the finest, the values of the
 * column as they are among them: a date is its own "Date", an instant is its own "Horodatage",
 * as the result grid shows it, right after "Date". The week is that of ISO 8601, so that
 * 2027-01-01 falls in the week 53 of 2026. An instant then gives its hour, its
 * minute, its second, its millisecond and its microsecond, the time truncated to that unit:
 * `2026-01-15 10:00:00` for its hour. The free slices and the parts are apart (`sliceUnits`,
 * `partChoices`).
 *
 * @param family
 *     Family of the type of the column; unknown for a result saved before its columns were
 *     typed.
 * @returns The choices, none for a column that holds no dates (`year` and `time` included).
 */
export function precisionChoices(family: TypeFamily | undefined): PrecisionChoice[] {
  return sliceUnits(family).flatMap((unit): PrecisionChoice[] => {
    const own = { precision: unit, key: unit, label: LABELS[unit]() }
    if (unit !== 'date') {
      return [own]
    }
    return family === 'date'
      ? [{ ...own, precision: 'none' }]
      : [own, { precision: 'none', key: 'timestamp', label: LABELS.timestamp() }]
  })
}

/**
 * Units a free slice of the dates of a column can take: down to the day for a date.
 *
 * @param family Family of the type of the column.
 * @returns The units, none for a column that holds no dates.
 */
export function sliceUnits(family: TypeFamily | undefined): readonly DateUnit[] {
  switch (family) {
    case 'date':
      return DATE_UNITS.filter((unit) => !TIME_UNITS.includes(unit))
    case 'datetime':
      return DATE_UNITS
    default:
      return []
  }
}

/**
 * Parts the dates of a column have.
 *
 * @param family Family of the type of the column.
 * @returns The parts and their label, none for a column that holds no dates.
 */
export function partChoices(
  family: TypeFamily | undefined,
): { precision: DatePart; label: string }[] {
  if (family !== 'date' && family !== 'datetime') {
    return []
  }
  const parts = DATE_PARTS.filter((part) => family === 'datetime' || !TIME_PARTS.includes(part))
  return parts.map((precision) => ({ precision, label: PART_LABELS[precision]() }))
}

/**
 * Can a level of this family take a precision?
 *
 * @param family Family of the type of the column.
 * @param precision Precision.
 */
export function canTake(family: TypeFamily | undefined, precision: DatePrecision): boolean {
  if (precision === 'none') {
    return true
  }
  const slice = readSlice(precision)
  return slice === null
    ? [...precisionChoices(family), ...partChoices(family)].some(
        (choice) => choice.precision === precision,
      )
    : sliceUnits(family).includes(slice.unit)
}

/**
 * Does a level cut the dates of its column into periods, some of which can hold no row? A
 * precision does, and a date as it is, day by day.
 *
 * @param family Family of the type of the column.
 * @param precision Precision of the level.
 */
export function hasPeriods(family: TypeFamily | undefined, precision: DatePrecision): boolean {
  return precision !== 'none' || family === 'date'
}

/**
 * Is a precision a part of the dates?
 *
 * @param precision Precision.
 */
export function isPart(precision: DatePrecision): precision is DatePart {
  return (DATE_PARTS as readonly string[]).includes(precision)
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
 * Name of a unit, in the singular or the plural of a number.
 *
 * @param unit Unit.
 * @param count Number of units.
 */
export function unitName(unit: DateUnit, count: number): string {
  return UNIT_NAMES[unit](count)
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

/**
 * Label of a precision: a period in the words of the menus, a slice by its number and its unit
 * (`15 minutes`), a part by its name.
 *
 * @param precision Precision, other than the values as they are.
 * @param short Is a period of the time named by its unit alone, as in the name of an element?
 */
export function precisionLabel(precision: Exclude<DatePrecision, 'none'>, short = false): string {
  const slice = readSlice(precision)
  if (slice !== null) {
    return `${slice.every} ${unitName(slice.unit, slice.every)}`
  }
  if (isPart(precision)) {
    return PART_LABELS[precision]()
  }
  const unit = precision as DateUnit
  return (short ? SHORT_LABELS[unit] : undefined)?.() ?? LABELS[unit]()
}
