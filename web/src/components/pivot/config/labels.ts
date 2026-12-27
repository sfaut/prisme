/**
 * Expressions and labels of the elements of the Pivoteur, in SQL: the
 * measures, the filters with their literals, and the names shown in the
 * zones.
 */

import { type PivotZone, type ZonePlace } from '../pivotConfig'
import type { PivotMeasure } from '../pivotEngine'
import {
  addsNumbers,
  concatOf,
  measurePrecision,
  separatorLiteral,
  shareOf,
  valuePrecision,
} from './measures'
import { isPart, precisionLabel } from './precisions'
import { type DateUnit, readSlice } from './slices'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { PivotConcat } from '@/api/generated/PivotConcat'
import type { PivotClasses } from '@/api/generated/PivotClasses'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotFilter } from '@/api/generated/PivotFilter'
import type { PivotShare } from '@/api/generated/PivotShare'
import type { PivotTest } from '@/api/generated/PivotTest'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Expression of a measure: `SUM(montant)`, `COUNT(DISTINCT ville)`, `MIN(ville)`, `COUNT(*)`, and
 * at a precision of its dates `MIN(vendue_le (Mois))`.
 *
 * @param measure Measure.
 * @param names Names of the columns of the result.
 */
export function measureExpression(measure: PivotMeasure, names: string[]): string {
  const name = withPrecisionLabel(names[measure.column] ?? '?', measurePrecision(measure))
  switch (measure.aggregate) {
    case 'count_star':
      return 'COUNT(*)'
    case 'count':
      return `COUNT(${name})`
    case 'count_distinct':
      return `COUNT(DISTINCT ${name})`
    case 'sum':
      return `SUM(${name})`
    case 'sum_distinct':
      return `SUM(DISTINCT ${name})`
    case 'avg':
      return `AVG(${name})`
    case 'avg_distinct':
      return `AVG(DISTINCT ${name})`
    case 'min':
      return `MIN(${name})`
    case 'max':
      return `MAX(${name})`
    case 'group_concat':
      return concatExpression(name, concatOf(measure), names)
  }
}

/**
 * Expression of a `GROUP_CONCAT`, as MariaDB writes it, its separator always written:
 * `GROUP_CONCAT(DISTINCT ville ORDER BY montant DESC, d SEPARATOR ', ' LIMIT 5 OFFSET 1)`.
 *
 * @param name Name of its column, with its precision.
 * @param concat Settings.
 * @param names Names of the columns of the result.
 */
function concatExpression(name: string, concat: PivotConcat, names: string[]): string {
  const keys = (concat.order ?? []).map(
    ({ column, descending }) => `${names[column] ?? '?'}${descending ? ' DESC' : ''}`,
  )
  const parts = [
    concat.distinct ? 'DISTINCT ' : '',
    name,
    keys.length > 0 ? ` ORDER BY ${keys.join(', ')}` : '',
    ` SEPARATOR ${separatorLiteral(concat.separator)}`,
    concat.limit === undefined ? '' : ` LIMIT ${concat.limit}`,
    concat.offset ? ` OFFSET ${concat.offset}` : '',
  ]
  return `GROUP_CONCAT(${parts.join('')})`
}

/**
 * Label of an aggregate in the menu of a measure: its expression for the column of the measure,
 * without the settings of a `GROUP_CONCAT`, `GROUP_CONCAT(ville)`.
 *
 * @param measure Aggregate, column and precision.
 * @param names Names of the columns of the result.
 */
export function aggregateLabel(measure: PivotMeasure, names: string[]): string {
  if (measure.aggregate === 'group_concat') {
    const name = withPrecisionLabel(names[measure.column] ?? '?', measurePrecision(measure))
    return `GROUP_CONCAT(${name})`
  }
  return measureExpression(measure, names)
}

/**
 * Sign of each comparison, as ANSI SQL writes it.
 */
const COMPARISON_SIGNS = {
  equal: '=',
  not_equal: '<>',
  less: '<',
  less_or_equal: '<=',
  greater: '>',
  greater_or_equal: '>=',
}

/**
 * Family of the values of a filter at a period, for their literals: a year is a number, a day a
 * date, an hour, a minute, a second, a millisecond or a microsecond an instant, and the other
 * periods are texts.
 */
const UNIT_FAMILIES: Record<DateUnit, TypeFamily> = {
  century: 'text',
  decade: 'text',
  year: 'integer',
  half: 'text',
  quarter: 'text',
  month: 'text',
  week: 'text',
  date: 'date',
  hour: 'datetime',
  minute: 'datetime',
  second: 'datetime',
  millisecond: 'datetime',
  microsecond: 'datetime',
}

/**
 * Family of the values of a filter at a precision: a free slice is named as a period of its unit,
 * and a part by the text of its number (`03`).
 *
 * @param precision Precision, other than the values as they are.
 */
function periodFamily(precision: Exclude<DatePrecision, 'none'>): TypeFamily {
  if (isPart(precision)) {
    return 'text'
  }
  return UNIT_FAMILIES[readSlice(precision)?.unit ?? (precision as DateUnit)]
}

/**
 * Form of the time of the label of each precision of the time, after its day and a space: the
 * fields below its unit at 0, then the digits of the fraction it writes.
 */
export const INSTANT_FORMS: Record<
  'hour' | 'minute' | 'second' | 'millisecond' | 'microsecond',
  { time: RegExp; refusal: (example: string) => string; example: string }
> = {
  hour: {
    time: /^([01]\d|2[0-3]):00:00$/,
    refusal: (example) => t('pivot.form.hour', { example }),
    example: '2026-01-15 10:00:00',
  },
  minute: {
    time: /^([01]\d|2[0-3]):[0-5]\d:00$/,
    refusal: (example) => t('pivot.form.minute', { example }),
    example: '2026-01-15 10:30:00',
  },
  second: {
    time: /^([01]\d|2[0-3]):[0-5]\d:[0-5]\d$/,
    refusal: (example) => t('pivot.form.second', { example }),
    example: '2026-01-15 10:30:15',
  },
  millisecond: {
    time: /^([01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{3}$/,
    refusal: (example) => t('pivot.form.millisecond', { example }),
    example: '2026-01-15 10:30:15.123',
  },
  microsecond: {
    time: /^([01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{6}$/,
    refusal: (example) => t('pivot.form.microsecond', { example }),
    example: '2026-01-15 10:30:15.123456',
  },
}

/**
 * Values an expression of a filter writes at most.
 */
const LISTED_VALUES = 20

/**
 * Literal of a value in an expression: a number as it is, a date or an instant typed (D23), a text
 * between quotes, its quotes doubled.
 *
 * @param value Value.
 * @param family Family of the type of the value.
 */
function sqlLiteral(value: string, family: TypeFamily | undefined): string {
  switch (family) {
    case 'integer':
    case 'decimal':
    case 'float':
    case 'year':
      return value
    case 'date':
      return `DATE'${value}'`
    case 'datetime':
      return `TIMESTAMP'${value}'`
    case 'time':
      return `TIME'${value}'`
    default:
      return `'${value.replace(/'/g, "''")}'`
  }
}

/**
 * Family of the values of a measure: an integer for a count, a text for `GROUP_CONCAT`, that of
 * its column otherwise; a sum or an average holds numbers, even of a column without a type.
 *
 * @param measure Measure.
 * @param types Type of each column of the result.
 */
export function measureFamily(
  { aggregate, column }: PivotMeasure,
  types: ColumnTypeInfo[],
): TypeFamily | undefined {
  if (aggregate === 'group_concat') {
    return 'text'
  }
  return ['count_star', 'count', 'count_distinct'].includes(aggregate)
    ? 'integer'
    : (types[column]?.family ?? (addsNumbers(aggregate) ? 'decimal' : undefined))
}

/**
 * Name of a column with its precision: `vendue_le (Mois)`, `vue_le (Horodatage (µs))`,
 * `vue_le (15 minutes)`.
 *
 * @param name Name of the column.
 * @param precision What it keeps of its dates.
 */
function withPrecisionLabel(name: string, precision: DatePrecision): string {
  return precision === 'none' ? name : `${name} (${precisionLabel(precision, true)})`
}

/**
 * Expression of a test: `montant BETWEEN 1 AND 5`, `x IS NULL`, `?` for an operand still to give.
 *
 * @param subject Expression of the value.
 * @param test What the value passes, and what it compares to.
 * @param family Family of the type of the value.
 */
function testExpression(
  subject: string,
  { condition, operand, upper }: { condition: PivotTest; operand: string; upper: string },
  family: TypeFamily | undefined,
): string {
  const literal = (value: string) => (value === '' ? '?' : sqlLiteral(value, family))
  switch (condition) {
    case 'between':
      return `${subject} BETWEEN ${literal(operand)} AND ${literal(upper)}`
    case 'not_between':
      return `${subject} NOT BETWEEN ${literal(operand)} AND ${literal(upper)}`
    case 'is_null':
      return `${subject} IS NULL`
    case 'is_not_null':
      return `${subject} IS NOT NULL`
    default:
      return `${subject} ${COMPARISON_SIGNS[condition]} ${literal(operand)}`
  }
}

/**
 * Expression of a filter: `region IN ('Nord', 'Sud')`, `region IN ('Nord') OR region IS NULL`,
 * `region NOT IN ('Nord')`, `d (Mois) BETWEEN '2026-01' AND '2026-03'`, `SUM(montant) > 100`.
 * Without a value, the name of its column, or `?` as its operand.
 *
 * @param filter Filter.
 * @param names Names of the columns of the result.
 * @param types Type of each column of the result.
 */
function filterExpression(filter: PivotFilter, names: string[], types: ColumnTypeInfo[]): string {
  if (filter.kind === 'measure') {
    const { condition, operand, upper } = filter
    const precision = valuePrecision(filter)
    return testExpression(
      measureExpression(filter, names),
      { condition, operand, upper },
      precision === 'none' ? measureFamily(filter, types) : periodFamily(precision),
    )
  }
  const name = withPrecisionLabel(names[filter.column] ?? '?', filter.precision)
  const family =
    filter.precision === 'none' ? types[filter.column]?.family : periodFamily(filter.precision)
  const { condition, operand, upper } = filter
  if (condition !== 'in_list' && condition !== 'not_in_list') {
    return testExpression(name, { condition, operand, upper }, family)
  }
  const texts = filter.values.filter((value) => value !== null)
  const hasNull = condition === 'in_list' && texts.length < filter.values.length
  if (texts.length === 0) {
    return hasNull ? `${name} IS NULL` : name
  }
  const literals = texts.slice(0, LISTED_VALUES).map((value) => sqlLiteral(value, family))
  const list = texts.length > LISTED_VALUES ? [...literals, '…'] : literals
  const inList = `${name} ${condition === 'in_list' ? 'IN' : 'NOT IN'} (${list.join(', ')})`
  return hasNull ? `${inList} OR ${name} IS NULL` : inList
}

/**
 * What the expression of a measure shown as a share ends with, after its total: `SUM(montant)
 * (% ligne)`.
 */
export const SHARE_LABELS: Record<PivotShare['of'], () => string> = {
  row: () => t('pivot.share.row'),
  column: () => t('pivot.share.column'),
}

/**
 * Expression of an element: the name of the column of a level, with its precision
 * (`vendue_le (Mois)`) or its classes (`âge (classes de 10)`), the expression of a measure, with its share of a total
 * (`SUM(montant) (% ligne)`), or of a filter.
 *
 * @param config Configuration.
 * @param place Place of the element.
 * @param names Names of the columns of the result.
 * @param types Type of each column of the result, for the literals of a filter.
 */
export function elementExpression(
  config: PivotConfig,
  place: ZonePlace,
  names: string[],
  types: ColumnTypeInfo[] = [],
): string {
  if (place.zone === 'measures') {
    const measure = config.measures[place.index]
    if (measure === undefined) {
      return '?'
    }
    const share = shareOf(measure)
    const expression = measureExpression(measure, names)
    return share === undefined ? expression : `${expression} (${SHARE_LABELS[share.of]()})`
  }
  if (place.zone === 'filters') {
    const filter = config.filters[place.index]
    return filter === undefined ? '?' : filterExpression(filter, names, types)
  }
  const level = config[place.zone][place.index]
  const name = names[level?.column ?? -1] ?? '?'
  return level?.classes === undefined
    ? withPrecisionLabel(name, level?.precision ?? 'none')
    : `${name} (${classesLabel(level.classes)})`
}

/**
 * Label of the classes of a level: `classes de 10`, `20 classes`.
 *
 * @param classes Classes.
 */
function classesLabel({ width, count = 0 }: PivotClasses): string {
  return width === undefined
    ? t('pivot.classes.by_count', { count }, count)
    : t('pivot.classes.by_width', { width })
}

/**
 * Label of an element: its name, or its expression without one (F-12).
 *
 * @param config Configuration.
 * @param place Place of the element.
 * @param names Names of the columns of the result.
 * @param types Type of each column of the result, for the literals of a filter.
 */
export function elementLabel(
  config: PivotConfig,
  place: ZonePlace,
  names: string[],
  types: ColumnTypeInfo[] = [],
): string {
  const name = config[place.zone][place.index]?.name ?? ''
  return name === '' ? elementExpression(config, place, names, types) : name
}

/**
 * Labels of the elements of a zone.
 *
 * @param config Configuration.
 * @param zone Zone.
 * @param names Names of the columns of the result.
 */
export function zoneLabels(config: PivotConfig, zone: PivotZone, names: string[]): string[] {
  return config[zone].map((_, index) => elementLabel(config, { zone, index }, names))
}
