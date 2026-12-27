/**
 * Changes of the configuration of the Pivoteur by the user: an element
 * placed, moved, removed, renamed, or given an aggregate, a share, a
 * precision or a filter.
 */

import { type ZonePlace } from '../pivotConfig'
import type { PivotMeasure } from '../pivotEngine'
import { isRanged } from './filters'
import { elementExpression, measureFamily } from './labels'
import { withFollowedTargets } from './layout'
import { concatOf, filterable, keptPrecision, measurePrecision, takesShare } from './measures'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { PivotEmptyPeriods } from '@/api/generated/PivotEmptyPeriods'
import type { NamedMeasure } from '@/api/generated/NamedMeasure'
import type { PivotConcat } from '@/api/generated/PivotConcat'
import type { PivotClasses } from '@/api/generated/PivotClasses'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotFilter } from '@/api/generated/PivotFilter'
import type { PivotLevel } from '@/api/generated/PivotLevel'
import type { PivotShare } from '@/api/generated/PivotShare'

/**
 * Column of an element of a zone.
 *
 * @param config Configuration.
 * @param place Place of the element.
 */
export function columnAt(config: PivotConfig, place: ZonePlace): number | undefined {
  return config[place.zone][place.index]?.column
}

/**
 * Configuration without one of its elements, its sorts left as they are.
 *
 * @param config Configuration.
 * @param place Place of the element to remove.
 */
function withoutElement(config: PivotConfig, place: ZonePlace): PivotConfig {
  const without = <T>(items: T[]) => items.filter((_, index) => index !== place.index)
  return {
    ...config,
    rows: place.zone === 'rows' ? without(config.rows) : config.rows,
    columns: place.zone === 'columns' ? without(config.columns) : config.columns,
    measures: place.zone === 'measures' ? without(config.measures) : config.measures,
    filters: place.zone === 'filters' ? without(config.filters) : config.filters,
  }
}

/**
 * Configuration without one of its elements.
 *
 * @param config Configuration.
 * @param place Place of the element to remove.
 */
export function removeElement(config: PivotConfig, place: ZonePlace): PivotConfig {
  return withFollowedTargets(config, withoutElement(config, place))
}

/**
 * Places a column in the filters, at a position: a filter moved among the filters, a measure copied
 * into a filter on it, whose values are still to give, or a column, which leaves its axis with its
 * precision if it comes from one, into a new filter. Numbers and dates start on `BETWEEN`, the other
 * columns on the list of their values, and the other measures on `=`. A measure no filter reads
 * (`filterable`) changes nothing.
 *
 * @param config Configuration.
 * @param column Index of the column.
 * @param index Position of the filter.
 * @param from Place of the moved element, `null` for a new element.
 * @param types Type of each column of the result.
 */
function placeFilter(
  config: PivotConfig,
  column: number,
  index: number,
  from: ZonePlace | null,
  types: ColumnTypeInfo[],
): PivotConfig {
  const insert = (base: PivotConfig, filter: PivotFilter, at: number) => ({
    ...base,
    filters: [...base.filters.slice(0, at), filter, ...base.filters.slice(at)],
  })
  const moved = from?.zone === 'filters' ? config.filters[from.index] : undefined
  if (from !== null && moved !== undefined) {
    return insert(withoutElement(config, from), moved, from.index < index ? index - 1 : index)
  }
  const measure = from?.zone === 'measures' ? config.measures[from.index] : undefined
  if (measure !== undefined && !filterable(measure.aggregate)) {
    return config
  }
  if (measure !== undefined) {
    const filter: PivotFilter = {
      kind: 'measure',
      aggregate: measure.aggregate,
      column,
      name: '',
      precision: keptPrecision(measure.aggregate, measure.precision),
      condition: isRanged(measureFamily(measure, types)) ? 'between' : 'equal',
      operand: '',
      upper: '',
      level_precision: 'none',
    }
    return insert(config, filter, index)
  }
  const level =
    from?.zone === 'rows' || from?.zone === 'columns' ? config[from.zone][from.index] : undefined
  const base = from === null ? config : removeElement(config, from)
  const filter: PivotFilter = {
    kind: 'column',
    column,
    name: '',
    precision: level?.precision ?? 'none',
    condition: isRanged(types[column]?.family) ? 'between' : 'in_list',
    values: [],
    operand: '',
    upper: '',
  }
  return insert(base, filter, index)
}

/**
 * Places a column in a zone, at a position: a new element, whatever the zones already hold, or one
 * moved from another place.
 *
 * A level moved keeps its name, and a measure moved stays the same measure, with its name; a column
 * that becomes a measure takes the aggregate given, and a measure that becomes a level loses its
 * name, but keeps its precision. A filter that leaves the filters also loses its name; on a
 * measure, its aggregate and its precision stay when it becomes a measure, and its precision or
 * that of a filter on a column when it becomes a level.
 *
 * @param config Configuration.
 * @param column Index of the column.
 * @param aggregate Aggregate of the column if it becomes a measure (`defaultAggregate`).
 * @param to Zone and position of the element; a position beyond the end places it last.
 * @param from Place of the moved element, `null` for a new element.
 * @param types Type of each column of the result, for the condition of a new filter.
 */
export function placeColumn(
  config: PivotConfig,
  column: number,
  aggregate: PivotMeasure['aggregate'],
  to: ZonePlace,
  from: ZonePlace | null,
  types: ColumnTypeInfo[] = [],
): PivotConfig {
  if (to.zone === 'filters') {
    return placeFilter(config, column, to.index, from, types)
  }
  const moved = from?.zone === 'measures' ? config.measures[from.index] : undefined
  const filter = from?.zone === 'filters' ? config.filters[from.index] : undefined
  const level =
    from?.zone === 'rows' || from?.zone === 'columns' ? config[from.zone][from.index] : undefined
  const result = from === null ? config : withoutElement(config, from)
  // Removing an element before the target, in the same zone, shifts the target.
  const index = from?.zone === to.zone && from.index < to.index ? to.index - 1 : to.index
  const insert = <T>(items: T[], item: T) => [...items.slice(0, index), item, ...items.slice(index)]
  const measureFilter = filter?.kind === 'measure' ? filter : undefined
  const newLevel: PivotLevel = level ?? {
    column,
    name: '',
    precision:
      filter?.kind === 'column' ? filter.precision : measurePrecision(moved ?? measureFilter),
  }
  return withFollowedTargets(config, {
    ...result,
    rows: to.zone === 'rows' ? insert(result.rows, newLevel) : result.rows,
    columns: to.zone === 'columns' ? insert(result.columns, newLevel) : result.columns,
    measures:
      to.zone === 'measures'
        ? insert(
            result.measures,
            moved ?? {
              aggregate: measureFilter?.aggregate ?? aggregate,
              column,
              name: '',
              precision:
                measureFilter && keptPrecision(measureFilter.aggregate, measureFilter.precision),
            },
          )
        : result.measures,
  })
}

/**
 * Changes the aggregate of a measure, which keeps its name, and its precision if the new aggregate
 * takes one. A `GROUP_CONCAT` starts with the default settings, which another aggregate leaves.
 *
 * @param config Configuration.
 * @param index Position of the measure.
 * @param aggregate New aggregate.
 */
export function withAggregate(
  config: PivotConfig,
  index: number,
  aggregate: PivotMeasure['aggregate'],
): PivotConfig {
  return {
    ...config,
    measures: config.measures.map((measure, position) => {
      if (position !== index) {
        return measure
      }
      const changed: NamedMeasure = {
        ...measure,
        aggregate,
        precision: keptPrecision(aggregate, measure.precision),
      }
      if (!takesShare(aggregate)) {
        delete changed.share
      }
      if (aggregate === 'group_concat') {
        return { ...changed, concat: concatOf(measure) }
      }
      delete changed.concat
      return changed
    }),
  }
}

/**
 * Changes the share of a total a count, a sum or an average shows, which keeps its name, its sorts
 * and its widths: `undefined` brings its values back as they are.
 *
 * @param config Configuration.
 * @param index Position of the measure.
 * @param share New share, absent for the values as they are.
 */
export function withShare(
  config: PivotConfig,
  index: number,
  share: PivotShare | undefined,
): PivotConfig {
  return {
    ...config,
    measures: config.measures.map((measure, position) => {
      if (position !== index || !takesShare(measure.aggregate)) {
        return measure
      }
      const changed: NamedMeasure = { ...measure, share }
      if (share === undefined) {
        delete changed.share
      }
      return changed
    }),
  }
}

/**
 * Changes the settings of a `GROUP_CONCAT`, which keeps its name, its sorts and its widths.
 *
 * @param config Configuration.
 * @param index Position of the measure.
 * @param concat New settings.
 */
export function withConcat(config: PivotConfig, index: number, concat: PivotConcat): PivotConfig {
  return {
    ...config,
    measures: config.measures.map((measure, position) =>
      position === index && measure.aggregate === 'group_concat' ? { ...measure, concat } : measure,
    ),
  }
}

/**
 * Changes the precision of a level, which keeps its name and the filters that read it, or of a
 * measure, which keeps its name, its sorts and its widths, as with a new aggregate.
 *
 * @param config Configuration.
 * @param place Place of the level or of the measure.
 * @param precision New precision.
 */
export function withPrecision(
  config: PivotConfig,
  place: ZonePlace & { zone: 'rows' | 'columns' | 'measures' },
  precision: DatePrecision,
): PivotConfig {
  if (place.zone === 'measures') {
    return {
      ...config,
      measures: config.measures.map((measure, index) =>
        index === place.index
          ? { ...measure, precision: keptPrecision(measure.aggregate, precision) }
          : measure,
      ),
    }
  }
  const changed = config[place.zone][place.index]
  return withFollowedTargets(config, {
    ...config,
    [place.zone]: config[place.zone].map((level, index) =>
      index === place.index ? { ...level, precision } : level,
    ),
    filters: config.filters.map((filter) =>
      filter.kind === 'measure' &&
      filter.level === changed?.column &&
      filter.level_precision === changed?.precision
        ? { ...filter, level_precision: precision }
        : filter,
    ),
  })
}

/**
 * Puts the numbers of a level in classes, or gives its values as they are.
 *
 * @param config Configuration.
 * @param place Place of the level.
 * @param classes Classes, `undefined` for the values as they are.
 */
export function withClasses(
  config: PivotConfig,
  place: ZonePlace & { zone: 'rows' | 'columns' },
  classes: PivotClasses | undefined,
): PivotConfig {
  return withFollowedTargets(config, {
    ...config,
    [place.zone]: config[place.zone].map((level, index) =>
      index === place.index ? { ...level, classes } : level,
    ),
  })
}

/**
 * Shows the periods or the classes of a level that hold no row, with a value, or leaves them out.
 *
 * @param config Configuration.
 * @param place Place of the level.
 * @param empty Value of these periods, `undefined` to leave them out.
 */
export function withEmptyPeriods(
  config: PivotConfig,
  place: ZonePlace & { zone: 'rows' | 'columns' },
  empty: PivotEmptyPeriods | undefined,
): PivotConfig {
  return {
    ...config,
    [place.zone]: config[place.zone].map((level, index) =>
      index === place.index ? { ...level, empty_periods: empty } : level,
    ),
  }
}

/**
 * Replaces a filter.
 *
 * @param config Configuration.
 * @param index Position of the filter.
 * @param filter New filter.
 */
export function withFilter(config: PivotConfig, index: number, filter: PivotFilter): PivotConfig {
  return {
    ...config,
    filters: config.filters.map((item, position) => (position === index ? filter : item)),
  }
}

/**
 * Names an element. A name empty, or equal to the expression of the element, removes its name:
 * the element shows its expression again.
 *
 * @param config Configuration.
 * @param place Place of the element.
 * @param name Name typed.
 * @param names Names of the columns of the result.
 * @param types Type of each column of the result, for the literals of a filter.
 */
export function withName(
  config: PivotConfig,
  place: ZonePlace,
  name: string,
  names: string[],
  types: ColumnTypeInfo[] = [],
): PivotConfig {
  const trimmed = name.trim()
  const kept = trimmed === elementExpression(config, place, names, types) ? '' : trimmed
  const rename = <T extends { name: string }>(items: T[]) =>
    items.map((item, index) => (index === place.index ? { ...item, name: kept } : item))
  return {
    ...config,
    rows: place.zone === 'rows' ? rename(config.rows) : config.rows,
    columns: place.zone === 'columns' ? rename(config.columns) : config.columns,
    measures: place.zone === 'measures' ? rename(config.measures) : config.measures,
    filters: place.zone === 'filters' ? rename(config.filters) : config.filters,
  }
}
