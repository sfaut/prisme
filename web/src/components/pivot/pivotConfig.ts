/**
 * Configuration of the Pivoteur for a result tab: the columns of the result placed in the zones
 * Lignes, Colonnes, Mesures and Filtres (`PivotSections.vue`), the names given to them, and the labels
 * of their elements.
 *
 * In this first slice, a level is a column of the result, by its index, and a measure is
 * `COUNT(*)` or an aggregate of a column (`measureExpression`); the expressions come with the
 * parser. Each element can take a name, its alias (F-17), shown instead of its expression (F-12):
 * the name of its column for a level. A level of dates takes a precision, what it keeps of them
 * (`precisionChoices`), and so do `COUNT(DISTINCT col)`, `MIN`, `MAX` and `GROUP_CONCAT` of dates,
 * which then read its periods (`takesPrecision`): `MIN(d (Mois))`. `GROUP_CONCAT`, of MariaDB,
 * takes its settings too (`withConcat`), written as MariaDB writes them; its longest text is a
 * setting of the user, which the request carries. No filter reads it (`filterable`). A column can
 * be placed several times, in a zone and on both axes, each element on its own: `d (Année)` in the
 * columns and `d (Mois)` in the rows. A level of dates can show the periods that hold no row, with
 * a value of their own (`withEmptyPeriods`). A level of numbers can put them in classes
 * (`withClasses`), whose empty ones show in the same way.
 * Each change gives a new configuration; the panel computes again only when the request to the
 * engine (`engineRequest`) changes, a name changing only the labels, a sort only their layout
 * (`engineOrder`).
 *
 * A level has its direction (C-11), which it keeps wherever it goes; on each axis, the values of a
 * node of the other axis can rank the nodes instead (C-13), named by their values. Such a sort
 * lasts as long as the levels of that other axis and its measure (`withFollowedTargets`). A column
 * of values keeps the width given to it, named the same way, as long as the levels of the columns
 * stay, and follows its measure; a level keeps the width of its column of labels wherever it goes
 * (`withColumnWidth`, `withLabelWidth`).
 *
 * The lines take a form (C-07), and repeat the labels of their groups if asked. Each axis shows its
 * grand total and the subtotal of each level if asked, a setting that follows the level wherever
 * it goes (F-36). All of it only lays the table out again (`engineLayout`).
 *
 * A filter (F-19) keeps the rows whose value of a column, at a precision of its dates, passes a
 * condition: a list of values (F-21), or a test (`PivotTest`); or those of the groups whose measure
 * passes a test (F-44). Its groups are those of a level of an axis with the levels above it, by
 * default the deepest level of the rows (`filterLevels`). A filter that lacks a value has no effect
 * (`activeFilters`). A column dragged from an axis moves into the filters with its precision, a
 * measure dragged there is copied, and a column of the list gives a new filter each time; numbers
 * and dates start on `BETWEEN`, the other columns on the list (`placeFilter`).
 *
 * An element can be hidden for a while (`withHidden`): it keeps its place, its settings, its sorts
 * and its widths, and the table reads the configuration without it (`shownConfig`), whose elements
 * it names by their position among those shown (`storedIndex`).
 *
 * The configuration is saved with its tab, whose query can change: it keeps the names of the
 * columns it was made for, and follows them in the columns of a new result (`fittedConfig`). Its
 * types are those of the server (`crates/server/src/tab_pivot.rs`).
 *
 * This module holds the zones, the hidden elements and the fitting to a new result; the rest is
 * in `config/`: the measures (`measures`), the precisions of the dates (`precisions`), the filters (`filters`), the
 * request to the engine (`engine`), the layout of the table (`layout`), the expressions and
 * labels (`labels`), and the changes made by the user (`edits`).
 */

import { measurePrecision } from './config/measures'
import { hasClasses } from './config/classes'
import { canTake } from './config/precisions'
import type { PivotMeasure } from './pivotEngine'
import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { NamedMeasure } from '@/api/generated/NamedMeasure'
import type { PivotColumnWidth } from '@/api/generated/PivotColumnWidth'
import type { PivotCondition } from '@/api/generated/PivotCondition'
import type { PivotConfig } from '@/api/generated/PivotConfig'
import type { PivotFilter } from '@/api/generated/PivotFilter'
import type { PivotLevel } from '@/api/generated/PivotLevel'
import type { PivotTest } from '@/api/generated/PivotTest'
import type { TabPivot } from '@/api/generated/TabPivot'
import { sameColumns } from '@/components/result/resultGrid'

export type { DatePrecision } from '@/api/generated/DatePrecision'
export type { PivotEmptyPeriods } from '@/api/generated/PivotEmptyPeriods'
export type { NamedMeasure } from '@/api/generated/NamedMeasure'
export type { PivotConcat } from '@/api/generated/PivotConcat'
export type { PivotShare } from '@/api/generated/PivotShare'
export type { PivotCondition, PivotConfig, PivotFilter, PivotLevel, PivotTest }

/**
 * Filter on a measure.
 */
export type PivotMeasureFilter = Extract<PivotFilter, { kind: 'measure' }>

/**
 * Filter on a column.
 */
export type PivotColumnFilter = Extract<PivotFilter, { kind: 'column' }>

/**
 * Zone of the panel.
 */
export type PivotZone = 'rows' | 'columns' | 'measures' | 'filters'

/**
 * Place of an element in a zone.
 */
export interface ZonePlace {
  /**
   * Zone.
   */
  zone: PivotZone
  /**
   * Position in the zone, from 0.
   */
  index: number
}

/**
 * Axis of the table, by the zone of its levels.
 */
export type PivotAxis = 'rows' | 'columns'

/**
 * Field of the configuration that holds the sort by values of each axis.
 */
export const VALUE_SORT = { rows: 'sort_lines', columns: 'sort_columns' } as const

/**
 * Field of the configuration that leaves out the grand total of each axis.
 */
export const WITHOUT_TOTAL = { rows: 'without_row_total', columns: 'without_column_total' } as const

/**
 * Section of the panel whose width the user sets: the columns of the result, or the zones. The
 * table takes the rest.
 */
export type PivotSection = 'fields' | 'zones'

/**
 * Fields of the configuration that hold the width of each section: in CSS
 * pixels (`px`), and in steps of the spacing scale in a configuration saved
 * before (`steps`), read in pixels and replaced by the first width set.
 */
export const SECTION_WIDTH = {
  fields: { px: 'fields_px', steps: 'fields_width' },
  zones: { px: 'zones_px', steps: 'zones_width' },
} as const

/**
 * Configuration without any element.
 */
export function emptyConfig(): PivotConfig {
  return { rows: [], columns: [], measures: [], filters: [] }
}

/**
 * Is the configuration without any element?
 *
 * @param config Configuration.
 */
export function isEmptyConfig(config: PivotConfig): boolean {
  return !hasTable(config) && config.filters.length === 0
}

/**
 * Does the configuration ask for a table? Filters alone do not.
 *
 * @param config Configuration.
 */
export function hasTable(config: PivotConfig): boolean {
  return config.rows.length > 0 || config.columns.length > 0 || config.measures.length > 0
}

/**
 * Element of a zone, which can be hidden.
 */
type PivotElement = PivotLevel | NamedMeasure | PivotFilter

/**
 * Is an element hidden?
 *
 * @param element Element.
 */
export function isHidden(element: PivotElement | undefined): boolean {
  return element?.hidden === true
}

/**
 * Position of each element of a zone among those shown.
 *
 * @param elements Elements of the zone.
 * @returns For each element, its position among those shown, -1 when it is hidden.
 */
function shownPositions(elements: PivotElement[]): number[] {
  let shown = 0
  return elements.map((element) => (isHidden(element) ? -1 : shown++))
}

/**
 * Configuration the table reads: the one given, without its hidden elements, whose sorts and
 * widths stay. These name the measures by their position among the measures shown; those of a
 * hidden measure wait for it. The values of the nodes they name stay as they are: under a hidden
 * level, a node the table no longer holds ranks nothing and takes no width, until the level comes
 * back. The columns rank by the first measure shown.
 *
 * @param config Configuration.
 * @returns The configuration itself when no element is hidden.
 */
export function shownConfig(config: PivotConfig): PivotConfig {
  const zones = [config.rows, config.columns, config.measures, config.filters]
  if (!zones.some((elements) => elements.some(isHidden))) {
    return config
  }
  const shown = <T extends PivotElement>(elements: T[]) =>
    elements.filter((element) => !isHidden(element))
  const positions = shownPositions(config.measures)
  const position = (measure: number) => positions[measure] ?? -1
  const lines = config.sort_lines
  const measures = shown(config.measures)
  const widths = (config.column_widths ?? []).flatMap((width): PivotColumnWidth[] =>
    position(width.measure) >= 0 ? [{ ...width, measure: position(width.measure) }] : [],
  )
  return {
    ...config,
    rows: shown(config.rows),
    columns: shown(config.columns),
    measures,
    filters: shown(config.filters),
    sort_lines:
      lines === undefined || position(lines.measure) < 0
        ? undefined
        : { ...lines, measure: position(lines.measure) },
    sort_columns: measures.length > 0 ? config.sort_columns : undefined,
    column_widths: widths.length > 0 ? widths : undefined,
  }
}

/**
 * Position in its zone of an element the table names by its position among those shown
 * (`shownConfig`).
 *
 * @param config Configuration.
 * @param zone Zone.
 * @param index Position among the elements shown.
 * @returns The position in the zone; the one given when the zone shows no element.
 */
export function storedIndex(config: PivotConfig, zone: PivotZone, index: number): number {
  const position = shownPositions(config[zone]).indexOf(index)
  return position < 0 ? index : position
}

/**
 * Configuration after an element is hidden, or shown again. It keeps its place, its settings, its
 * sorts and its widths, which come back with it.
 *
 * @param config Configuration.
 * @param place Place of the element.
 * @param hidden Is the element hidden?
 */
export function withHidden(config: PivotConfig, place: ZonePlace, hidden: boolean): PivotConfig {
  const set = <T extends PivotElement>(elements: T[]) =>
    elements.map((element, index): T => {
      if (index !== place.index) {
        return element
      }
      const changed: T = { ...element }
      if (hidden) {
        changed.hidden = true
      } else {
        delete changed.hidden
      }
      return changed
    })
  return {
    ...config,
    rows: place.zone === 'rows' ? set(config.rows) : config.rows,
    columns: place.zone === 'columns' ? set(config.columns) : config.columns,
    measures: place.zone === 'measures' ? set(config.measures) : config.measures,
    filters: place.zone === 'filters' ? set(config.filters) : config.filters,
  }
}

/**
 * Where each column of a result went in the columns of a new one, by name, the n-th of a repeated
 * name going to the n-th of that name.
 *
 * @param fields Names of the columns of the former result.
 * @param columns Names of the columns of the new result.
 * @returns Index of each former column in the new result, absent for a lost column.
 */
function movedColumns(fields: string[], columns: string[]): (number | undefined)[] {
  const free = new Map<string, number[]>()
  columns.forEach((name, index) => free.set(name, [...(free.get(name) ?? []), index]))
  return fields.map((name) => free.get(name)?.shift())
}

/**
 * Configuration whose levels follow their columns by name; the element of a lost column leaves,
 * except `COUNT(*)`, which reads no column, and takes the first one for its menu. A filter whose
 * level is lost goes back to the default level.
 *
 * @param pivot Configuration, with the columns it was made for.
 * @param columns Names of the columns of the result.
 */
function followedConfig(pivot: TabPivot, columns: string[]): PivotConfig {
  const { fields, config } = pivot
  const { sort_lines, sort_columns, column_widths, ...settings } = config
  const moved = movedColumns(fields, columns)
  const follow = <T extends { column: number }>(item: T, column: number | undefined) =>
    column === undefined ? [] : [{ ...item, column }]
  const levels = (items: PivotConfig['rows']) =>
    items.flatMap((item) => follow(item, moved[item.column]))
  // The keys of the order of a `GROUP_CONCAT` follow their columns too; a key lost leaves.
  const concat = (measure: NamedMeasure): NamedMeasure =>
    measure.concat?.order === undefined
      ? measure
      : {
          ...measure,
          concat: {
            ...measure.concat,
            order: measure.concat.order.flatMap((key) => follow(key, moved[key.column])),
          },
        }
  const followed: PivotConfig = {
    ...settings,
    rows: levels(config.rows),
    columns: levels(config.columns),
    measures: config.measures.flatMap((measure) =>
      follow(
        concat(measure),
        moved[measure.column] ?? (measure.aggregate === 'count_star' ? 0 : undefined),
      ),
    ),
    filters: config.filters.flatMap((filter): PivotFilter[] => {
      if (filter.kind === 'column') {
        return follow(filter, moved[filter.column])
      }
      const column = moved[filter.column] ?? (filter.aggregate === 'count_star' ? 0 : undefined)
      const level = filter.level === undefined ? undefined : moved[filter.level]
      const level_precision = level === undefined ? 'none' : filter.level_precision
      return follow({ ...filter, level, level_precision }, column)
    }),
  }
  const whole =
    followed.rows.length === config.rows.length &&
    followed.columns.length === config.columns.length &&
    followed.measures.length === config.measures.length
  return whole ? { ...followed, sort_lines, sort_columns, column_widths } : followed
}

/**
 * Configuration whose levels, measures and filters keep only the precisions their columns can take:
 * a column that holds no dates any more gives its values as they are, and so does one put in classes
 * that holds no numbers any more. A filter loses what it
 * compared to, the values of a period having no meaning for the values as they are. A column
 * without a type keeps its precision.
 *
 * @param config Configuration.
 * @param types Type of each column of the result.
 * @returns The configuration itself when each element keeps its precision.
 */
function withPossiblePrecisions(config: PivotConfig, types: ColumnTypeInfo[]): PivotConfig {
  const possible = ({ column, precision }: Pick<PivotLevel, 'column' | 'precision'>) => {
    const type = types[column]
    return type === undefined || canTake(type.family, precision)
  }
  const classed = ({ column, classes }: PivotLevel) => {
    const type = types[column]
    return classes === undefined || type === undefined || hasClasses(type.family)
  }
  const fit = (levels: PivotLevel[]) =>
    levels.map((level): PivotLevel => {
      if (possible(level) && classed(level)) {
        return level
      }
      const precision = possible(level) ? level.precision : 'none'
      return { ...level, precision, classes: classed(level) ? level.classes : undefined }
    })
  const measureFits = (measure: PivotMeasure) =>
    possible({ column: measure.column, precision: measurePrecision(measure) })
  const measures = config.measures.map((measure) =>
    measureFits(measure) ? measure : { ...measure, precision: undefined },
  )
  const filters = config.filters.map((filter): PivotFilter => {
    if (filter.kind === 'column') {
      return possible(filter)
        ? filter
        : { ...filter, precision: 'none', values: [], operand: '', upper: '' }
    }
    const values = measureFits(filter)
      ? filter
      : { ...filter, precision: undefined, operand: '', upper: '' }
    // A filter goes on reading the level whose precision leaves.
    const fits =
      filter.level === undefined ||
      possible({ column: filter.level, precision: filter.level_precision })
    return fits ? values : { ...values, level_precision: 'none' }
  })
  const fitted =
    filters.every((filter, index) => filter === config.filters[index]) &&
    config.measures.every(measureFits)
  const levels = [...config.rows, ...config.columns]
  if (fitted && levels.every((level) => possible(level) && classed(level))) {
    return config
  }
  return { ...config, rows: fit(config.rows), columns: fit(config.columns), measures, filters }
}

/**
 * Configuration of a tab fitted to the columns of its result, which may have changed since it was
 * made: their names (`followedConfig`) and their types (`withPossiblePrecisions`).
 *
 * @param pivot Configuration, with the columns it was made for.
 * @param columns Names of the columns of the result.
 * @param types
 *     Type of each column of the result; none for a result saved before its columns were typed.
 * @returns The configuration itself when there is nothing to fit.
 */
export function fittedConfig(
  pivot: TabPivot,
  columns: string[],
  types: ColumnTypeInfo[],
): PivotConfig {
  if (isEmptyConfig(pivot.config)) {
    return pivot.config
  }
  const followed = sameColumns(pivot.fields, columns)
    ? pivot.config
    : followedConfig(pivot, columns)
  return withPossiblePrecisions(followed, types)
}

/**
 * Level a filter on a measure was given, by its column and its precision, when it is still on an
 * axis. The same level placed twice reads the first.
 *
 * @param config Configuration.
 * @param filter Filter.
 * @returns The level, none for the default level.
 */
export function chosenLevel(
  config: PivotConfig,
  filter: PivotMeasureFilter,
): PivotLevel | undefined {
  return [...config.rows, ...config.columns].find(
    ({ column, precision }) => column === filter.level && precision === filter.level_precision,
  )
}
