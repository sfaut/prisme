/**
 * The source that comes with the library: data already in the page, drawn as it is, or grouped
 * and computed when `compute` asks.
 */

import type {
  ChartColumn,
  ChartData,
  ChartTable,
  Columns,
  DataSource,
  DataQuery,
  Bin,
  Rows,
  Value,
} from '../contracts/data'
import type { Dimension } from '../contracts/spec'
import { PARTS } from '../dates/parts'
import { PERIODS } from '../dates/slices'
import { ChartError } from '../messages'
import { aggregate, type Compute, COMPUTES, valueOfNothing } from './aggregates'
import { BEYOND, extentOf, groupBy, type Groups, LEFT_OUT, WITHOUT_NUMBER } from './groups'
import { readSource, type Source } from './source'
import { nameOfGroup, nameOfMeasure, readNumbers } from './values'

/**
 * Rows or columns, in the page. They are read at each question, and never modified.
 *
 * @param data Rows, one object each, or columns, one list of values each.
 */
export function dataSource(data: Rows | Columns): DataSource {
  return {
    capabilities: {
      computes: [...COMPUTES],
      periods: [...PERIODS],
      intervals: true,
      parts: [...PARTS],
      bins: true,
    },
    async read(query) {
      const source = readSource(data)
      const computed = query.measures.some(({ compute }) => compute !== undefined)
      return computed ? compute(source, query) : pick(source, query)
    },
  }
}

/**
 * Is it a source, and not columns, one of which may be named `read`?
 *
 * @param data What a chart is given.
 */
export function isSource(data: ChartData | undefined): data is DataSource {
  return typeof (data as { read?: unknown } | undefined)?.read === 'function'
}

/**
 * Source of what a chart is given.
 *
 * @param data Rows, columns or a source.
 * @throws ChartError Without any.
 */
export function sourceOf(data: ChartData | undefined): DataSource {
  if (data === undefined || data === null) {
    const expected = 'rows, columns, or a source that reads them'
    throw new ChartError('setting-missing', { path: 'data', expected })
  }
  return isSource(data) ? data : dataSource(data)
}

/**
 * Type of the values of a column.
 *
 * @param values Values.
 * @param group Group they come from.
 */
function typeOf(values: readonly Value[], group: Dimension): ChartColumn['type'] {
  if (group.type !== undefined) return group.type
  const numbers = values.every((value) => typeof value !== 'string')
  return numbers && values.some((value) => value !== null) ? 'number' : 'text'
}

/**
 * Takes the columns as they are, in the order of the data.
 *
 * @param source Data.
 * @param query Question, without a computation.
 */
function pick(source: Source, query: DataQuery): ChartTable {
  const groups = query.groups.map((group) => {
    const values = source.column(group.field)
    return { name: nameOfGroup(group), type: typeOf(values, group), values }
  })
  const measures = query.measures.map((measure): ChartColumn => {
    const values = readNumbers(source.column(measure.field), measure.field)
    return { name: nameOfMeasure(measure), type: 'number', values }
  })
  const [first] = query.groups
  const extent = first?.type === 'date' ? extentOf(groups[0]?.values ?? [], first) : null
  return { columns: [...groups, ...measures], ...(extent === null ? {} : { extent }) }
}

/**
 * The rows put together by every group at once.
 */
interface Cells {
  /**
   * Number of the cell of each row, negative for a row left out.
   */
  codes: number[]

  /**
   * Group of each cell, column by column.
   */
  groups: number[][]
}

/**
 * Puts the rows of one same combination of groups in one cell.
 *
 * @param columns Groups of each column.
 * @param length Number of rows.
 */
function combine(columns: readonly Groups[], length: number): Cells {
  let codes = Array.from({ length }, () => 0)
  let groups: number[][] = [[]]
  for (const { codes: own, names } of columns) {
    const width = names.length + 1
    const cells = new Map<number, number>()
    const next: number[][] = []
    codes = codes.map((code, row) => {
      const group = own[row] as number
      if (code < 0) return code
      if (group < 0) return group
      const key = code * width + group
      const known = cells.get(key)
      if (known !== undefined) return known
      cells.set(key, next.length)
      next.push([...(groups[code] as number[]), group])
      return next.length - 1
    })
    groups = next
  }
  return { codes, groups }
}

/**
 * Compares two cells by the order of their groups, the first column first.
 *
 * @param a Groups of a cell.
 * @param b Groups of another.
 */
function byGroups(a: readonly number[], b: readonly number[]): number {
  const column = a.findIndex((group, index) => group !== b[index])
  return column < 0 ? 0 : (a[column] as number) - (b[column] as number)
}

/**
 * The cells of the answer: those with rows, then those of the periods without data, every one in
 * the order of the groups.
 *
 * @param cells Cells with rows.
 * @param columns Groups of each column.
 */
function complete(
  cells: Cells,
  columns: readonly Groups[],
): { groups: number[]; from: number | null }[] {
  const present = cells.groups.map((groups, from) => ({ groups, from }))
  const [periods] = columns
  if (periods === undefined || !periods.filled) {
    return present.toSorted((a, b) => byGroups(a.groups, b.groups))
  }
  const lines = new Map<string, number[]>()
  const known = new Map<string, number>()
  for (const { groups, from } of present) {
    const rest = groups.slice(1)
    lines.set(rest.join(), rest)
    known.set(groups.join(), from)
  }
  const order = [...lines.values()].toSorted(byGroups)
  return periods.names.flatMap((_, period) =>
    order.map((rest) => {
      const groups = [period, ...rest]
      return { groups, from: known.get(groups.join()) ?? null }
    }),
  )
}

/**
 * Rows left out, and what tells each reason.
 */
const LEFT = [
  [LEFT_OUT, 'date-missing'],
  [WITHOUT_NUMBER, 'number-missing'],
  [BEYOND, 'bins-beyond-bounds'],
] as const

/**
 * Groups the rows and computes a figure per group.
 *
 * @param source Data.
 * @param query Question, with a computation for each measure.
 */
function compute(source: Source, query: DataQuery): ChartTable {
  const columns = query.groups.map((group) => groupBy(source.column(group.field), group))
  const cells = combine(columns, source.length)
  const shown = complete(cells, columns)
  const measures = query.measures.map((measure): ChartColumn => {
    const name = measure.compute as Compute
    if (!COMPUTES.includes(name)) {
      throw new ChartError('compute-unknown', { compute: name, known: COMPUTES.join(', ') })
    }
    const values = source.column(measure.field)
    // Every value counts, a text as well: only the other computations need numbers.
    const numbers = name === 'count' ? values.map((value) => (value === null ? null : 1)) : null
    const read = numbers ?? readNumbers(values, measure.field)
    const figures = aggregate(name, cells.codes, cells.groups.length, (row) => read[row] ?? null)
    return {
      name: nameOfMeasure(measure),
      type: 'number',
      values: shown.map(({ from }) =>
        from === null ? valueOfNothing(name) : (figures[from] ?? null),
      ),
    }
  })
  const groups = query.groups.map((group, index): ChartColumn => {
    const { names, type } = columns[index] as Groups
    const values = shown.map((cell) => names[cell.groups[index] as number] ?? null)
    return { name: nameOfGroup(group), type, values }
  })
  const absent = shown.flatMap(({ from }, row) => (from === null ? [row] : []))
  const { classes } = columns[0] ?? {}
  const notes = [
    ...LEFT.map(([left, code]) => ({
      code,
      count: cells.codes.reduce((count, cell) => count + (cell === left ? 1 : 0), 0),
    })).filter(({ count }) => count > 0),
    ...(columns[0]?.overflow === true ? [{ code: 'periods-not-filled', count: 1 }] : []),
  ]
  const extent = columns[0]?.extent ?? null
  return {
    columns: [...groups, ...measures],
    ...(absent.length > 0 ? { empty: absent } : {}),
    ...(extent === null ? {} : { extent }),
    ...(classes === undefined
      ? {}
      : { bins: shown.map(({ groups: [own] }) => classes[own as number] as Bin) }),
    ...(notes.length > 0 ? { notes } : {}),
  }
}
