/**
 * What a chart draws of a result: for each place (X, Y, series…), the columns that fit it, the one
 * proposed after the types, and the one chosen. Only the choices of the user are saved, by name: a
 * column that has left the result, or that a kind cannot take, gives its place to the proposal.
 *
 * X is the main group of every kind: the axis, the slices, the source of the flows, the names of a
 * ranking. A chart keeps its columns when its kind changes.
 */

import type { ChartKind } from '../settings/kinds'
import type { ChartValues } from '../settings/values'
import { ROWS } from '../pivotSource'
import { type Field, isDated, isFigure, isNumber, NONE, YEARS } from './fields'
import { type Grouping, isPart } from './grouping'

/**
 * Computations offered; without one, the values are drawn as they are.
 */
export const COMPUTES = ['sum', 'avg', 'count', 'min', 'max', NONE] as const

/**
 * What a chart draws, every place settled.
 */
export interface DataChoices {
  /**
   * Column of X; the numbers cut in classes of a histogram, the names of a ranking; `null` for a
   * gauge, or for a result without a column that fits.
   */
  x: string | null
  /**
   * Figures, one at least; `ROWS` counts the rows.
   */
  y: string[]
  compute: string
  /**
   * Column of the series, or the target of the flows; `YEARS`, `NONE`.
   */
  series: string
  /**
   * Levels of a pie, after X.
   */
  levels: string[]
  /**
   * Dates or values along which a ranking changes; `NONE` for a podium.
   */
  along: string
  /**
   * Grouping of the dates of X, or of those a ranking follows.
   */
  grouping: Grouping | 'auto'
  /**
   * Number of periods in a slice.
   */
  every: number
}

/**
 * Kinds that draw several figures.
 */
export function hasSeveralFigures(kind: ChartKind): boolean {
  return kind === 'line' || kind === 'bar' || kind === 'radar' || kind === 'gauge'
}

/**
 * Has a kind a group of its own for X? A gauge has figures alone.
 */
export function hasX(kind: ChartKind): boolean {
  return kind !== 'gauge'
}

/**
 * Kinds without a column of series.
 */
const WITHOUT_SERIES: readonly ChartKind[] = [
  'pie',
  'donut',
  'ranking',
  'funnel',
  'gauge',
  'radial',
  'calendar',
]

/**
 * Can a kind take a column of series, or the target of the flows?
 */
export function hasSeries(kind: ChartKind): boolean {
  return !WITHOUT_SERIES.includes(kind)
}

/**
 * Can a kind have one series per year, the dates being grouped all years together?
 */
export function hasYears(kind: ChartKind): boolean {
  return kind === 'heatmap' || (hasSeries(kind) && hasSeveralFigures(kind))
}

/**
 * Does a kind group the dates as asked? A calendar has days.
 */
export function groupsDates(kind: ChartKind): boolean {
  return kind !== 'calendar'
}

/**
 * Is it a pie, with or without a hole?
 *
 * @param kind Kind.
 */
function isRound(kind: ChartKind): boolean {
  return kind === 'pie' || kind === 'donut'
}

/**
 * Columns offered for X.
 *
 * @param kind Kind of the chart.
 * @param fields Columns of the result.
 */
export function xFields(kind: ChartKind, fields: Field[]): Field[] {
  if (!hasX(kind)) return []
  if (kind === 'calendar') return fields.filter(isDated)
  return kind === 'histogram' ? fields.filter(isNumber) : fields
}

/**
 * Column proposed for X: dates along an axis, names elsewhere.
 *
 * @param kind Kind of the chart.
 * @param fields Columns of the result.
 */
function proposedX(kind: ChartKind, fields: Field[]): Field | undefined {
  if (!hasX(kind)) return undefined
  if (kind === 'calendar') return fields.find(isDated)
  if (kind === 'histogram') {
    return fields.find(isFigure) ?? fields.find(isNumber)
  }
  const dated = fields.find(isDated)
  const named = fields.find((field) => !isNumber(field) && !isDated(field))
  const along = kind === 'line' || kind === 'bar' || kind === 'heatmap'
  return (
    (along ? (dated ?? named) : (named ?? dated)) ??
    fields.find((field) => !isFigure(field)) ??
    fields[0]
  )
}

/**
 * Columns offered as figures: those of numbers, unless their values are counted.
 *
 * @param fields Columns of the result.
 * @param compute Computation chosen.
 */
export function yFields(fields: Field[], compute: string): Field[] {
  return compute === 'count' ? fields : fields.filter(isNumber)
}

/**
 * A text saved for a place, `null` for none.
 *
 * @param values Values of the chart.
 * @param name Name of the place.
 */
function chosen(values: ChartValues, name: string): string | null {
  const value = values[name]
  return typeof value === 'string' ? value : null
}

/**
 * Names saved for a place that takes several.
 *
 * @param values Values of the chart.
 * @param name Name of the place.
 */
function listed(values: ChartValues, name: string): string[] {
  const value = values[name]
  return Array.isArray(value) ? value : []
}

/**
 * Settles what a chart draws.
 *
 * @param kind Kind of the chart.
 * @param fields Columns of the result.
 * @param values Values changed in the chart.
 */
export function dataChoices(kind: ChartKind, fields: Field[], values: ChartValues): DataChoices {
  const has = (name: string | null, among = fields): name is string =>
    among.some((field) => field.name === name)
  const wanted = chosen(values, 'compute')
  const compute = COMPUTES.find((one) => one === wanted) ?? 'sum'

  const savedX = chosen(values, 'x')
  const x = has(savedX, xFields(kind, fields)) ? savedX : (proposedX(kind, fields)?.name ?? null)
  const free = fields.filter(({ name }) => name !== x)

  const figures = yFields(fields, compute)
  const savedY = listed(values, 'y').filter((name) => name === ROWS || has(name, figures))
  const proposedY = kind === 'histogram' ? undefined : free.find(isFigure)
  const y = savedY.length > 0 ? savedY : [proposedY?.name ?? ROWS]

  const savedAlong = chosen(values, 'along')
  const along = kind === 'ranking' && has(savedAlong, free) ? savedAlong : NONE
  const dates = kind === 'ranking' ? along : x
  // Dates are grouped to compute on them: values drawn as they are keep theirs.
  const isDate =
    groupsDates(kind) &&
    compute !== NONE &&
    fields.some((field) => field.name === dates && isDated(field))
  const grouping = isDate ? ((chosen(values, 'grouping') ?? 'auto') as Grouping | 'auto') : 'none'
  const every = values.every

  return {
    x,
    y: hasSeveralFigures(kind) ? y : y.slice(0, 1),
    compute,
    series: seriesOf(kind, free, chosen(values, 'series'), isPart(grouping), y),
    levels: isRound(kind) ? listed(values, 'levels').filter((name) => has(name, free)) : [],
    along,
    grouping,
    every: typeof every === 'number' && every >= 1 ? Math.floor(every) : 1,
  }
}

/**
 * Settles the series: the target of the flows is needed, and the years stay apart when the dates
 * are grouped all years together, as long as nobody asks otherwise.
 *
 * @param kind Kind of the chart.
 * @param free Columns other than X.
 * @param saved Column chosen, if any.
 * @param parted Are the dates of X grouped all years together?
 * @param y Figures.
 */
function seriesOf(
  kind: ChartKind,
  free: Field[],
  saved: string | null,
  parted: boolean,
  y: string[],
): string {
  if (!hasSeries(kind)) return NONE
  if (free.some(({ name }) => name === saved)) return saved!
  if (kind === 'sankey') {
    const others = free.filter(({ name }) => !y.includes(name))
    const target = others.find((field) => !isNumber(field) && !isDated(field)) ?? others[0]
    return target?.name ?? NONE
  }
  if (saved === NONE) return NONE
  if (hasYears(kind) && parted) return YEARS
  // The rows of a heatmap; one alone says little.
  const named = free.find((field) => !isNumber(field) && !isDated(field) && !y.includes(field.name))
  return kind === 'heatmap' ? (named?.name ?? NONE) : NONE
}
