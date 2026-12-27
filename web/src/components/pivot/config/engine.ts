/**
 * Request, order and layout that the configuration of the Pivoteur gives the
 * engine, and their comparisons: the panel computes again only when the
 * request changes.
 */

import { type PivotAxis } from '../pivotConfig'
import { DEFAULT_CONCAT_MAX_BYTES } from '../pivotEngine'
import type {
  PivotAxisOrder,
  PivotAxisTotals,
  PivotLayout,
  PivotMeasure,
  PivotOrder,
  PivotRequest,
  PivotRequestFilter,
  PivotRequestLevel,
  PivotValueTarget,
} from '../pivotEngine'
import { activeFilters, filterLevels } from './filters'
import { hasGrandTotal } from './layout'
import { concatOf, measurePrecision, shareOf } from './measures'
import { hasPeriods } from './precisions'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { PivotConcat } from '@/api/generated/PivotConcat'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotFilter } from '@/api/generated/PivotFilter'
import type { PivotLevel } from '@/api/generated/PivotLevel'
import type { PivotValueSort } from '@/api/generated/PivotValueSort'

/**
 * Settings of a `GROUP_CONCAT` the engine reads, copied, each one written: the same settings give
 * the same request.
 *
 * @param measure Measure.
 */
function engineConcat(measure: PivotMeasure): PivotConcat {
  const { distinct, order, separator, offset, limit } = concatOf(measure)
  return {
    distinct: distinct === true,
    order: (order ?? []).map(({ column, descending }) => ({
      column,
      descending: descending === true,
    })),
    separator,
    offset: offset ?? 0,
    ...(limit === undefined ? {} : { limit }),
  }
}

/**
 * Table to ask the engine for a configuration, without the names, which it does not read. It copies
 * what it reads of the configuration, which is reactive and could not go to the Worker.
 *
 * @param config Configuration.
 * @param concatMaxBytes Longest text of a `GROUP_CONCAT`, in bytes: a setting of the user.
 * @param types Type of each column of the result: the periods of a date as it is are its days.
 */
export function engineRequest(
  config: PivotConfig,
  concatMaxBytes: number = DEFAULT_CONCAT_MAX_BYTES,
  types: ColumnTypeInfo[] = [],
): PivotRequest {
  const levels = (items: PivotLevel[]) =>
    items.map(({ column, precision, classes }): PivotRequestLevel => ({
      column,
      precision: classes === undefined ? precision : { ...classes },
    }))
  const axis = (items: PivotLevel[]) =>
    levels(items).map((level, index): PivotRequestLevel => {
      const { precision, column } = level
      const empty = items[index]?.empty_periods
      const divided = typeof precision !== 'string' || hasPeriods(types[column]?.family, precision)
      if (empty === undefined || !divided) {
        return level
      }
      const value = typeof empty === 'string' ? empty : { ...empty }
      return { column, precision: precision === 'none' ? 'date' : precision, empty: { value } }
    })
  const measure = (item: PivotMeasure): PivotMeasure => {
    const precision = measurePrecision(item)
    const { aggregate, column } = item
    const read = precision === 'none' ? { aggregate, column } : { aggregate, column, precision }
    return aggregate === 'group_concat' ? { ...read, concat: engineConcat(item) } : read
  }
  const filter = (item: PivotFilter): PivotRequestFilter => {
    const { condition, operand, upper } = item
    if (item.kind === 'measure') {
      return {
        kind: 'measure',
        measure: measure(item),
        levels: levels(filterLevels(config, item)),
        test: { condition: item.condition, operand, upper },
      }
    }
    const level = { column: item.column, precision: item.precision }
    switch (condition) {
      case 'in_list':
        return { kind: 'values', level, values: [...item.values], excluded: false }
      case 'not_in_list': {
        const values = item.values.filter((value) => value !== null)
        return { kind: 'values', level, values, excluded: true }
      }
      default:
        return { kind: 'column', level, test: { condition, operand, upper } }
    }
  }
  const shown = (item: PivotMeasure): PivotMeasure => {
    const share = shareOf(item)
    return share === undefined ? measure(item) : { ...measure(item), share: { ...share } }
  }
  return {
    rows: axis(config.rows),
    columns: axis(config.columns),
    measures: config.measures.map(shown),
    filters: activeFilters(config).map(filter),
    concatMaxBytes,
  }
}

/**
 * Do two requests ask for the same table?
 *
 * @param a Request.
 * @param b Other request.
 */
export function sameRequest(a: PivotRequest, b: PivotRequest): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

/**
 * Order to ask the engine for a configuration. It copies what it reads of the configuration, which
 * is reactive and could not go to the Worker.
 *
 * @param config Configuration.
 */
export function engineOrder(config: PivotConfig): PivotOrder {
  const axis = (levels: PivotLevel[], sort: PivotValueSort | undefined): PivotAxisOrder => ({
    // All ascending: the order of a table just computed.
    descending: levels.some(({ descending }) => descending)
      ? levels.map(({ descending }) => descending === true)
      : [],
    values:
      sort === undefined
        ? null
        : { path: [...sort.path], measure: sort.measure, descending: sort.descending },
  })
  return {
    rows: axis(config.rows, config.sort_lines),
    columns: axis(config.columns, config.sort_columns),
  }
}

/**
 * Columns of values given a width, named by their values, whose positions the engine gives with the
 * table: copies of those of the configuration, which the Worker can receive.
 *
 * @param config Configuration.
 */
export function engineTargets(config: PivotConfig): PivotValueTarget[] {
  return (config.column_widths ?? []).map(({ path, measure }) => ({ path: [...path], measure }))
}

/**
 * Do two orders ask for the same layout?
 *
 * @param a Order.
 * @param b Other order.
 */
export function sameOrder(a: PivotOrder, b: PivotOrder): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}

/**
 * Totals of an axis, as the engine reads them.
 *
 * @param config Configuration.
 * @param axis Axis.
 */
function axisTotals(config: PivotConfig, axis: PivotAxis): PivotAxisTotals {
  const levels = config[axis]
  return {
    grandTotal: hasGrandTotal(config, axis),
    // Every subtotal: the layout of a table just computed.
    subtotals: levels.some(({ without_subtotal }) => without_subtotal)
      ? levels.map(({ without_subtotal }) => without_subtotal !== true)
      : [],
  }
}

/**
 * Layout to ask the engine for a configuration. It copies what it reads of the configuration,
 * which is reactive and could not go to the Worker.
 *
 * @param config Configuration.
 */
export function engineLayout(config: PivotConfig): PivotLayout {
  return {
    form: config.form ?? 'compact',
    rows: axisTotals(config, 'rows'),
    columns: axisTotals(config, 'columns'),
  }
}

/**
 * Do two layouts lay a table out in the same way?
 *
 * @param a Layout.
 * @param b Other layout.
 */
export function sameTableLayout(a: PivotLayout, b: PivotLayout): boolean {
  return JSON.stringify(a) === JSON.stringify(b)
}
