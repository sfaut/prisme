/**
 * Preparation of a table for the drawing: the values of X, and one list of figures per series, at
 * the same places. Nothing is computed here: a point given twice is an error.
 */

import type { ValueFormat } from '../contracts/chart'
import { writerOf } from './kinds'
import type { ChartColumn, ChartTable, Bin, Value } from '../contracts/data'
import type { ChartSpec } from '../contracts/spec'
import { readNumbers } from '../data/values'
import { ChartError } from '../messages'
import { placeValues, type Placing } from './places'

/**
 * A series of a chart.
 */
export interface Series {
  /**
   * Name in the data, by which the settings call it.
   */
  name: string

  /**
   * Name shown.
   */
  label: string

  /**
   * Column of its figures.
   */
  field: string

  /**
   * Place of the series in the data, from which it takes its color: a series keeps it when the
   * others are put in another order.
   */
  color: number

  /**
   * Figure at each value of X, `null` without one.
   */
  values: (number | null)[]

  /**
   * Whether each figure stands for a period without data.
   */
  empty: boolean[]
}

/**
 * What a chart draws, ready to be placed.
 */
export interface Model {
  /**
   * Values of X, in the order of the drawing.
   */
  x: Value[]

  /**
   * Where they stand along the axis.
   */
  placing: Placing

  /**
   * Bounds of each value of X, when they are bins of numbers.
   */
  bins?: Bin[] | undefined

  /**
   * Series, in the order of the drawing.
   */
  series: Series[]

  /**
   * First and last dates of the data, `null` when X does not group dates.
   */
  extent: ChartTable['extent'] | null

  /**
   * What the drawing must tell.
   */
  notes: NonNullable<ChartTable['notes']>
}

/**
 * Prepares a table whose groups are X, then the series if any.
 *
 * @param table Answer of the source, checked.
 * @param spec What to draw.
 * @param format Writes a value.
 * @throws ChartError When a point has several values.
 */
export function modelOf(table: ChartTable, spec: ChartSpec, format: ValueFormat): Model {
  const xs = table.columns[0]?.values ?? []
  const names = spec.series === undefined ? null : (table.columns[1]?.values ?? [])
  const measures = table.columns.slice(names === null ? 1 : 2)
  const places = numbersOf(xs)
  const groups = names === null ? new Map<Value, number>([[null, 0]]) : numbersOf(names)
  const empty = new Set(table.empty)
  const counts = countPoints(xs, names, places, groups)
  const twice = counts.findIndex((count) => count > 1)
  if (twice >= 0) {
    const x = [...places.keys()][Math.floor(twice / groups.size)]
    const name = [...groups.keys()][twice % groups.size]
    const point = [x, ...(names === null ? [] : [name])].map((one) => String(one)).join(', ')
    throw new ChartError('point-twice', { count: counts[twice] as number, point: `"${point}"` })
  }
  const write = writerOf(format, spec.series, 'label')
  const series = [...groups.keys()].flatMap((name, group) =>
    measures.map((column, measure): Series => {
      const named = (write: (value: number | string) => string) => {
        const own = names === null ? '' : name === null ? '—' : write(name)
        const parts = [own, ...(measures.length > 1 || own === '' ? [column.name] : [])]
        return parts.filter((part) => part !== '').join(', ')
      }
      return {
        name: named(String),
        label: named(write),
        field: spec.y[measure]?.field ?? column.name,
        color: group * measures.length + measure,
        values: Array.from({ length: places.size }, () => null),
        empty: Array.from({ length: places.size }, () => false),
      }
    }),
  )
  measures.forEach((column, measure) => {
    const figures = readNumbers(column.values, column.name)
    figures.forEach((figure, row) => {
      const place = places.get(xs[row] ?? null) as number
      const group = groups.get(names?.[row] ?? null) as number
      const one = series[group * measures.length + measure] as Series
      one.values[place] = figure
      one.empty[place] = empty.has(row)
    })
  })
  const model: Model = {
    x: [...places.keys()],
    placing: { kind: 'texts' },
    ...(table.bins === undefined ? {} : { bins: classesOf(table.bins, xs, places) }),
    series,
    extent: table.extent ?? null,
    notes: table.notes ?? [],
  }
  return arrange(model, spec, table.columns[0]?.type ?? 'text')
}

/**
 * Prepares a table that may have no X: its figures then stand at one place without a name.
 *
 * @param table Answer of the source, checked.
 * @param spec What to draw.
 * @param format Writes a value.
 * @throws ChartError When a point has several values.
 */
export function modelOfOne(table: ChartTable, spec: ChartSpec, format: ValueFormat): Model {
  if (spec.x !== undefined) return modelOf(table, spec, format)
  const values = table.columns[0]?.values.map(() => null) ?? []
  return modelOf(
    { ...table, columns: [{ name: '', type: 'text', values }, ...table.columns] },
    spec,
    format,
  )
}

/**
 * Bounds of each value of X, from those of the rows.
 *
 * @param bins Bounds of the bin of each row.
 * @param xs Value of X of each row.
 * @param places Number of each value of X.
 */
function classesOf(
  bins: readonly Bin[],
  xs: readonly Value[],
  places: ReadonlyMap<Value, number>,
): Bin[] {
  const own: Bin[] = []
  xs.forEach((x, row) => (own[places.get(x) as number] = bins[row] as Bin))
  return own
}

/**
 * Numbers values in the order they come.
 *
 * @param values Values.
 */
function numbersOf(values: readonly Value[]): Map<Value, number> {
  const numbers = new Map<Value, number>()
  for (const value of values) if (!numbers.has(value)) numbers.set(value, numbers.size)
  return numbers
}

/**
 * Counts the rows of each point, X after X.
 *
 * @param xs Value of X of each row.
 * @param names Series of each row, `null` without series.
 * @param places Number of each value of X.
 * @param groups Number of each series.
 */
function countPoints(
  xs: readonly Value[],
  names: readonly Value[] | null,
  places: ReadonlyMap<Value, number>,
  groups: ReadonlyMap<Value, number>,
): number[] {
  const counts = Array.from({ length: places.size * groups.size }, () => 0)
  xs.forEach((x, row) => {
    const point = (places.get(x) as number) * groups.size + (groups.get(names?.[row] ?? null) ?? 0)
    counts[point] = (counts[point] as number) + 1
  })
  return counts
}

/**
 * Puts the series, then X, in the order asked. A series that the order does not name comes after
 * those it names; a name without a series is left out. Numbers and dates come in their own order,
 * unless the greatest value is asked first: they are then names among others.
 *
 * @param model Series and values of X in the order of the data.
 * @param spec What to draw.
 * @param type Type of X.
 */
function arrange(model: Model, spec: ChartSpec, type: ChartColumn['type']): Model {
  const { seriesOrder = [], sort } = spec
  const rank = ({ name }: Series) =>
    seriesOrder.includes(name) ? seriesOrder.indexOf(name) : seriesOrder.length
  const series = model.series.toSorted((a, b) => rank(a) - rank(b))
  const sorted = { ...model, series }
  if (sort === 'value') {
    const totals = model.x.map((_, place) =>
      series.reduce((total, { values }) => total + (values[place] ?? 0), 0),
    )
    const places = [...totals.keys()]
    return move(
      sorted,
      places.toSorted((a, b) => (totals[b] as number) - (totals[a] as number)),
    )
  }
  if (type === 'text') return sorted
  const known = [...model.x.keys()].filter((place) => model.x[place] !== null)
  const placed = known.length === model.x.length ? sorted : leaveOut(sorted, known, type)
  const placing = placeValues(placed.x, type, spec.x?.field ?? '')
  if (!('at' in placing)) return placed
  const { at } = placing
  if (at.every((place, index) => index === 0 || place > (at[index - 1] as number))) {
    return { ...placed, placing }
  }
  const places = [...at.keys()].toSorted((a, b) => (at[a] as number) - (at[b] as number))
  return {
    ...move(placed, places),
    placing: { ...placing, at: places.map((place) => at[place] as number) },
  }
}

/**
 * Leaves out the value of X that is missing, which has no place among numbers or dates, and counts
 * the figures left out with it.
 *
 * @param model Model.
 * @param known Places of the others.
 * @param type Type of X.
 */
function leaveOut(model: Model, known: readonly number[], type: 'number' | 'date'): Model {
  const missing = model.x.indexOf(null)
  const count = model.series.filter(({ values }) => values[missing] !== null).length
  const note = { code: type === 'date' ? 'date-missing' : 'number-missing', count }
  return { ...move(model, known), notes: [...model.notes, note] }
}

/**
 * Takes the values of X, and the figures of each series, in another order.
 *
 * @param model Model.
 * @param places Places to take, in order.
 */
export function move(model: Model, places: readonly number[]): Model {
  const take = <T>(list: readonly T[]) => places.map((place) => list[place] as T)
  return {
    ...model,
    x: take(model.x),
    ...(model.bins === undefined ? {} : { bins: take(model.bins) }),
    series: model.series.map((one) => ({
      ...one,
      values: take(one.values),
      empty: take(one.empty),
    })),
  }
}
