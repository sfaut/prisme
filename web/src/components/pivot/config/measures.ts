/**
 * Measures of the Pivoteur: the precisions of the dates a level or a measure
 * takes, the aggregates each family of column takes, and the settings of
 * `GROUP_CONCAT` and of the shares.
 */

import { DEFAULT_SEPARATOR } from '../pivotEngine'
import type { PivotMeasure } from '../pivotEngine'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { PivotConcat } from '@/api/generated/PivotConcat'
import type { PivotShare } from '@/api/generated/PivotShare'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Key of a choice of precision in the menu of a level: its icon and its label. A date and a
 * level of its own dates (`none`) are both `date`, an instant of its own `timestamp`.
 */
export type PrecisionKey =
  | 'year'
  | 'quarter'
  | 'month'
  | 'week'
  | 'date'
  | 'timestamp'
  | 'hour'
  | 'minute'
  | 'second'
  | 'millisecond'
  | 'microsecond'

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
  year: () => t('pivot.precision.year'),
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
 * Precisions a level of this family can take, from the coarsest to the finest, the values of the
 * column as they are among them: a date is its own "Date", an instant is its own "Horodatage",
 * as the result grid shows it, right after "Date". The year and the week are those of ISO 8601,
 * so that 2027-01-01 falls in 2026 and in its week 53. An instant then gives its hour, its
 * minute, its second, its millisecond and its microsecond, the time truncated to that unit:
 * `2026-01-15 10:00:00` for its hour.
 *
 * @param family
 *     Family of the type of the column; unknown for a result saved before its columns were
 *     typed.
 * @returns The choices, none for a column that holds no dates (`year` and `time` included).
 */
export function precisionChoices(family: TypeFamily | undefined): PrecisionChoice[] {
  const choice = (precision: DatePrecision, key: PrecisionKey): PrecisionChoice => ({
    precision,
    key,
    label: LABELS[key](),
  })
  const periods: PrecisionChoice[] = [
    choice('year', 'year'),
    choice('quarter', 'quarter'),
    choice('month', 'month'),
    choice('week', 'week'),
  ]
  switch (family) {
    case 'date':
      return [...periods, choice('none', 'date')]
    case 'datetime':
      return [
        ...periods,
        choice('date', 'date'),
        choice('none', 'timestamp'),
        choice('hour', 'hour'),
        choice('minute', 'minute'),
        choice('second', 'second'),
        choice('millisecond', 'millisecond'),
        choice('microsecond', 'microsecond'),
      ]
    default:
      return []
  }
}

/**
 * Does an aggregate read the periods of a precision of the dates of its column? `COUNT(DISTINCT)`
 * counts them, `MIN` and `MAX` give the first or the last one, `GROUP_CONCAT` joins them; the
 * others read the cells as they are.
 *
 * @param aggregate Aggregate.
 */
export function takesPrecision(aggregate: PivotMeasure['aggregate']): boolean {
  return ['count_distinct', 'min', 'max', 'group_concat'].includes(aggregate)
}

/**
 * Can a filter read a measure of an aggregate? All of them but `GROUP_CONCAT`, whose texts no
 * filter compares yet.
 *
 * @param aggregate Aggregate.
 */
export function filterable(aggregate: PivotMeasure['aggregate']): boolean {
  return aggregate !== 'group_concat'
}

/**
 * Can a measure of an aggregate show the share each value makes of a total? Counts, sums and
 * averages, with or without `DISTINCT`: their values are numbers that divide.
 *
 * @param aggregate Aggregate.
 */
export function takesShare(aggregate: PivotMeasure['aggregate']): boolean {
  return aggregate !== 'min' && aggregate !== 'max' && aggregate !== 'group_concat'
}

/**
 * Share of a total a measure shows: its own, absent for its values as they are and for an
 * aggregate that takes none.
 *
 * @param measure Measure.
 */
export function shareOf(measure: PivotMeasure): PivotShare | undefined {
  return takesShare(measure.aggregate) ? measure.share : undefined
}

/**
 * Settings of a `GROUP_CONCAT`: those of the measure, the default ones without any, every value
 * in the order of the rows, separated by a comma and a space.
 *
 * @param measure Measure.
 */
export function concatOf(measure: PivotMeasure): PivotConcat {
  return measure.concat ?? { separator: DEFAULT_SEPARATOR }
}

/**
 * Characters a separator writes with a backslash, as MariaDB's literals do: a field of one line
 * cannot hold a line break.
 */
const SEPARATOR_ESCAPES: [string, string][] = [
  ['\\', '\\\\'],
  ['\n', '\\n'],
  ['\r', '\\r'],
  ['\t', '\\t'],
]

/**
 * Separator as its field writes it: a backslash, a line break, a carriage return and a tab written
 * with a backslash (`\\`, `\n`, `\r`, `\t`), the other characters as they are.
 *
 * @param separator Separator.
 */
export function escapeSeparator(separator: string): string {
  return SEPARATOR_ESCAPES.reduce(
    (text, [character, escape]) => text.split(character).join(escape),
    separator,
  )
}

/**
 * Separator typed in its field (`escapeSeparator`): `\\`, `\n`, `\r` and `\t` give their
 * character, another backslash stays as it is.
 *
 * @param text Text typed.
 */
export function unescapeSeparator(text: string): string {
  return text.replace(
    /\\([\\nrt])/g,
    (_, letter: string) => SEPARATOR_ESCAPES.find(([, escape]) => escape === `\\${letter}`)![0],
  )
}

/**
 * Separator as MariaDB writes it, between quotes: `', '`, `'\n'`, `'l''un'`.
 *
 * @param separator Separator.
 */
export function separatorLiteral(separator: string): string {
  return `'${escapeSeparator(separator).replace(/'/g, "''")}'`
}

/**
 * Precision a measure of an aggregate keeps: absent for the values as they are, and for an aggregate
 * that takes none.
 *
 * @param aggregate Aggregate of the measure.
 * @param precision Precision asked.
 */
export function keptPrecision(
  aggregate: PivotMeasure['aggregate'],
  precision: DatePrecision | undefined,
): DatePrecision | undefined {
  return takesPrecision(aggregate) && precision !== 'none' ? precision : undefined
}

/**
 * What a measure keeps of the dates of its column.
 *
 * @param measure Measure; none gives the values as they are.
 */
export function measurePrecision(measure: PivotMeasure | undefined): DatePrecision {
  return (measure && keptPrecision(measure.aggregate, measure.precision)) ?? 'none'
}

/**
 * Precision of the values of a measure, which a filter on it compares to: the periods `MIN` and
 * `MAX` give at a precision; `none` for the others, a count of periods being a number.
 *
 * @param measure Measure.
 */
export function valuePrecision(measure: PivotMeasure): DatePrecision {
  return measure.aggregate === 'min' || measure.aggregate === 'max'
    ? measurePrecision(measure)
    : 'none'
}

/**
 * Can a column of this family be summed? Integers and decimals exactly, floats as `DOUBLE`.
 *
 * @param family
 *     Family of the type of the column; unknown for a result saved before its columns were
 *     typed.
 */
export function summable(family: TypeFamily | undefined): boolean {
  return family === 'integer' || family === 'decimal' || family === 'float'
}

/**
 * Does an aggregate add up the numbers of its column? `SUM` and `AVG`, with or without `DISTINCT`.
 *
 * @param aggregate Aggregate.
 */
export function addsNumbers(aggregate: PivotMeasure['aggregate']): boolean {
  return ['sum', 'sum_distinct', 'avg', 'avg_distinct'].includes(aggregate)
}

/**
 * Aggregate of a column dropped into the measures. The sum of a key means nothing: `COUNT(*)` for
 * a column of a primary key, `COUNT(col)` for a foreign key, which can be NULL. Otherwise `SUM`
 * for a number, `COUNT` for the others (F-15).
 *
 * @param type Type of the column; none for a result saved before its columns were typed.
 * @param foreignKey Is the column part of a foreign key of its table?
 */
export function defaultAggregate(
  type: ColumnTypeInfo | undefined,
  foreignKey: boolean,
): PivotMeasure['aggregate'] {
  if (type?.origin?.primary_key) {
    return 'count_star'
  }
  return summable(type?.family) && !foreignKey ? 'sum' : 'count'
}
