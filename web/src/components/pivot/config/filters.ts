/**
 * Filters of the Pivoteur: the levels of a filter on a measure, the filters
 * that have an effect, and the values a condition accepts, by the family of
 * its column and the precision of its dates.
 */

import {
  type PivotColumnFilter,
  type PivotMeasureFilter,
  type ZonePlace,
  chosenLevel,
} from '../pivotConfig'
import type { PivotMeasure } from '../pivotEngine'
import { i18n } from '@/i18n'
import { INSTANT_FORMS, measureFamily } from './labels'

const t = i18n.global.t
import { summable, valuePrecision } from './measures'
import { type DatePart, isPart } from './precisions'
import { type DateUnit, readSlice } from './slices'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { PivotCondition } from '@/api/generated/PivotCondition'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotFilter } from '@/api/generated/PivotFilter'
import type { PivotLevel } from '@/api/generated/PivotLevel'
import type { TypeFamily } from '@/api/generated/TypeFamily'

/**
 * Levels whose values make the groups of a filter on a measure (F-44): its level and those above
 * it; by default all those of the rows, then, without any, all those of the columns. Without any
 * level, all the rows make one group.
 *
 * @param config Configuration.
 * @param filter Filter.
 */
export function filterLevels(config: PivotConfig, filter: PivotMeasureFilter): PivotLevel[] {
  const level = chosenLevel(config, filter)
  for (const axis of [config.rows, config.columns]) {
    const index = axis.findIndex(
      ({ column, precision }) => column === level?.column && precision === level?.precision,
    )
    if (index >= 0) {
      return axis.slice(0, index + 1)
    }
  }
  return config.rows.length > 0 ? config.rows : config.columns
}

/**
 * Number of values a test compares to.
 *
 * @param condition Condition of a filter.
 * @returns 2 for bounds, 1 for an operand, 0 for `IS NULL`, `IS NOT NULL` and the lists.
 */
export function operandCount(condition: PivotCondition): 0 | 1 | 2 {
  switch (condition) {
    case 'between':
    case 'not_between':
      return 2
    case 'in_list':
    case 'not_in_list':
    case 'is_null':
    case 'is_not_null':
      return 0
    default:
      return 1
  }
}

/**
 * Does a filter have an effect? A list needs a value, and a test its operands. `NOT IN` writes no
 * NULL: as in SQL, it would keep no row, which a click must not do by accident.
 *
 * @param filter Filter.
 */
function hasEffect(filter: PivotFilter): boolean {
  switch (filter.condition) {
    case 'in_list':
      return filter.values.length > 0
    case 'not_in_list':
      return filter.values.some((value) => value !== null)
    case 'is_null':
    case 'is_not_null':
      return true
    default:
      return filter.operand !== '' && (operandCount(filter.condition) === 1 || filter.upper !== '')
  }
}

/**
 * Filters that have an effect (`hasEffect`). The engine reads only these and names them by their
 * rank here.
 *
 * @param config Configuration.
 */
export function activeFilters(config: PivotConfig): PivotFilter[] {
  return config.filters.filter(hasEffect)
}

/**
 * Place of a filter the engine names by its rank.
 *
 * @param config Configuration.
 * @param rank Rank of the filter among those that have an effect (`activeFilters`).
 */
export function activeFilterPlace(config: PivotConfig, rank: number): ZonePlace {
  const filter = activeFilters(config)[rank]
  return { zone: 'filters', index: filter === undefined ? -1 : config.filters.indexOf(filter) }
}

/**
 * Exact number, as the engine reads it.
 */
const EXACT_NUMBER = /^[+-]?(\d+(\.\d*)?|\.\d+)$/

/**
 * Float, as the engine reads it.
 */
const FLOAT_NUMBER = /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/

/**
 * Date of the calendar, years 0001 to 9999.
 */
function isCalendarDate(text: string): boolean {
  const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text)
  if (parts === null) {
    return false
  }
  const [year, month, day] = parts.slice(1).map(Number) as [number, number, number]
  // The years 2000 to 2399 have the leap years of any cycle of 400 years.
  const days = new Date(Date.UTC(2000 + (year % 400), month, 0)).getUTCDate()
  return year >= 1 && month >= 1 && month <= 12 && day >= 1 && day <= days
}

/**
 * Hour of the day, as the engine reads it: `25:00:00` stops a computation, and cannot be typed.
 */
const HOUR = /^([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d+)?$/

/**
 * Form of the values a filter compares to.
 */
interface ValueForm {
  /**
   * Does a text have this form?
   */
  accepts: (text: string) => boolean
  /**
   * Message of the refusal of another text.
   */
  refusal: string
  /**
   * Text of this form, shown in an empty field.
   */
  example: string
}

/**
 * Form of the values of a family; none for a text, which compares whatever it holds.
 *
 * @param family Family of the type of the values.
 */
function familyForm(family: TypeFamily | undefined): ValueForm | null {
  switch (family) {
    case 'integer':
    case 'decimal':
      return {
        accepts: (text) => EXACT_NUMBER.test(text),
        refusal: t('pivot.form.number'),
        example: '100',
      }
    case 'float':
      return {
        accepts: (text) => FLOAT_NUMBER.test(text),
        refusal: t('pivot.form.float'),
        example: '100',
      }
    case 'date':
      return {
        accepts: isCalendarDate,
        refusal: t('pivot.form.date'),
        example: '2026-01-15',
      }
    case 'datetime':
      return {
        accepts: (text) =>
          isCalendarDate(text.slice(0, 10)) && text[10] === ' ' && HOUR.test(text.slice(11)),
        refusal: t('pivot.form.instant'),
        example: '2026-01-15 10:30:00',
      }
    case 'time':
      return {
        accepts: (text) => HOUR.test(text),
        refusal: t('pivot.form.time'),
        example: '10:30:00',
      }
    case 'year':
      return {
        accepts: (text) => /^\d{4}$/.test(text),
        refusal: t('pivot.form.year'),
        example: '2026',
      }
    default:
      return null
  }
}

/**
 * Labels of the values of each part of a date, on as many digits as its largest value.
 */
const PART_FORMS: Record<DatePart, { text: RegExp; example: string }> = {
  part_quarter: { text: /^[1-4]$/, example: '1' },
  part_month: { text: /^(0[1-9]|1[0-2])$/, example: '01' },
  part_week: { text: /^(0[1-9]|[1-4]\d|5[0-3])$/, example: '03' },
  part_monthday: { text: /^(0[1-9]|[12]\d|3[01])$/, example: '09' },
  part_weekday: { text: /^[1-7]$/, example: '1' },
  part_hour: { text: /^([01]\d|2[0-3])$/, example: '09' },
  part_minute: { text: /^[0-5]\d$/, example: '05' },
  part_second: { text: /^[0-5]\d$/, example: '05' },
}

/**
 * Form of the labels of a precision, which sort in the order of time. A free slice is named as the
 * period of its unit it starts on.
 *
 * @param precision Precision of a filter.
 */
function periodForm(precision: Exclude<DatePrecision, 'none'>): ValueForm {
  if (isPart(precision)) {
    const { text: form, example } = PART_FORMS[precision]
    return {
      accepts: (text) => form.test(text),
      refusal: t('pivot.form.part', { example }),
      example,
    }
  }
  return unitForm(readSlice(precision)?.unit ?? (precision as DateUnit))
}

/**
 * Form of the labels of a period.
 *
 * @param unit Unit of the period.
 */
function unitForm(unit: DateUnit): ValueForm {
  switch (unit) {
    case 'century':
      return {
        accepts: (text) => /^\d\dXX$/.test(text),
        refusal: t('pivot.form.century'),
        example: '20XX',
      }
    case 'decade':
      return {
        accepts: (text) => /^\d{3}X$/.test(text),
        refusal: t('pivot.form.decade'),
        example: '202X',
      }
    case 'half':
      return {
        accepts: (text) => /^(?!0000)\d{4}-H[12]$/.test(text),
        refusal: t('pivot.form.half'),
        example: '2026-H1',
      }
    case 'year':
      return {
        accepts: (text) => /^(?!0000)\d{4}$/.test(text),
        refusal: t('pivot.form.year'),
        example: '2026',
      }
    case 'quarter':
      return {
        accepts: (text) => /^(?!0000)\d{4}-T[1-4]$/.test(text),
        refusal: t('pivot.form.quarter'),
        example: '2026-T1',
      }
    case 'month':
      return {
        accepts: (text) => /^(?!0000)\d{4}-(0[1-9]|1[0-2])$/.test(text),
        refusal: t('pivot.form.month'),
        example: '2026-01',
      }
    case 'week':
      return {
        accepts: (text) => /^(?!0000)\d{4}-S(0[1-9]|[1-4]\d|5[0-3])$/.test(text),
        refusal: t('pivot.form.week'),
        example: '2026-S03',
      }
    case 'date':
      return {
        accepts: isCalendarDate,
        refusal: t('pivot.form.date'),
        example: '2026-01-15',
      }
    default: {
      const { time, refusal, example } = INSTANT_FORMS[unit]
      return {
        accepts: (text) =>
          isCalendarDate(text.slice(0, 10)) && text[10] === ' ' && time.test(text.slice(11)),
        refusal: refusal(example),
        example,
      }
    }
  }
}

/**
 * Form of the values a filter on a column or on a measure compares to.
 *
 * @param filter Filter, or its measure.
 * @param types Type of each column of the result.
 */
function valueForm(
  filter: PivotMeasure | PivotColumnFilter,
  types: ColumnTypeInfo[],
): ValueForm | null {
  if ('aggregate' in filter) {
    const precision = valuePrecision(filter)
    return precision === 'none' ? familyForm(measureFamily(filter, types)) : periodForm(precision)
  }
  return filter.precision === 'none'
    ? familyForm(types[filter.column]?.family)
    : periodForm(filter.precision)
}

/**
 * Why a value cannot compare with what a filter reads. A date, an instant, an hour or a period
 * compares as text: its form is required so that the order of the text is that of time.
 *
 * @param filter Filter, or its measure.
 * @param operand Value, not empty.
 * @param types Type of each column of the result.
 * @returns The message of the refusal, `null` for a value accepted.
 */
export function operandRefusal(
  filter: PivotMeasure | PivotColumnFilter,
  operand: string,
  types: ColumnTypeInfo[],
): string | null {
  const form = valueForm(filter, types)
  return form === null || form.accepts(operand) ? null : form.refusal
}

/**
 * Text of the form a filter awaits, shown in an empty field.
 *
 * @param filter Filter.
 * @param types Type of each column of the result.
 * @returns The example, empty for a text.
 */
export function operandExample(filter: PivotFilter, types: ColumnTypeInfo[]): string {
  return valueForm(filter, types)?.example ?? ''
}

/**
 * Does a filter hold a value that cannot compare with what it reads, after a change of its aggregate
 * or of the type of its column?
 *
 * @param filter Filter.
 * @param types Type of each column of the result.
 */
export function isRefused(filter: PivotFilter, types: ColumnTypeInfo[]): boolean {
  const count = operandCount(filter.condition)
  const values = [filter.operand, filter.upper].slice(0, count)
  return values.some((value) => value !== '' && operandRefusal(filter, value, types) !== null)
}

/**
 * Do numbers or dates sit in an order that a range of values can read?
 *
 * @param family Family of the type of the values.
 */
export function isRanged(family: TypeFamily | undefined): boolean {
  return (
    summable(family) ||
    family === 'date' ||
    family === 'datetime' ||
    family === 'time' ||
    family === 'year'
  )
}
