/**
 * Figures of a chart computed by the engine of the Pivoteur: the source that Prisme gives to
 * Abscisse (`packages/abscisse`), so that a chart and a pivot table of one result show the same
 * numbers. The X of the chart is the level of the rows, its levels and its series those of the
 * columns. A chart that computes nothing draws the rows of the result as they are.
 *
 * It answers as `dataSource` of Abscisse does, which computes in the page: neutral names of the
 * periods (`2026-Q1`), rows without a date left out and told, periods without a row added, first
 * and last dates, classes of numbers and what falls out of them. The texts come in the order of the
 * rows, as an `ORDER BY` puts them, where a pivot table sorts them.
 */

import {
  type Bins,
  ChartError,
  type ChartColumn,
  type ChartTable,
  dataSource,
  type DataSource,
  type DataQuery,
  type DatePart,
  type Dimension,
  type MessageCode,
  type Bin,
  type Period,
  type Value,
} from 'abscisse'

import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { DatePrecision } from '@/api/generated/DatePrecision'
import type { PivotClasses } from '@/api/generated/PivotClasses'
import type { TypeFamily } from '@/api/generated/TypeFamily'
import type { Cell } from '@/api/querySession/state'
import { DEFAULT_CLASSES } from '@/components/pivot/config/classes'
import type { DateUnit } from '@/components/pivot/config/slices'
import type { PivotClient, PivotTable } from '@/components/pivot/pivotClient'
import {
  LABEL_ORDER,
  PivotError,
  type PivotColumn,
  type PivotLine,
  type PivotMeasure,
  type PivotRequestLevel,
  type PivotValue,
  type PivotWindow,
} from '@/components/pivot/pivotEngine'
import { periodNames } from './periodNames'

/**
 * Result whose figures a chart asks for.
 */
export interface ChartResult {
  /**
   * Names of its columns, which the chart asks by.
   */
  names: string[]
  /**
   * Type of each column.
   */
  types: ColumnTypeInfo[]
  /**
   * Rows shown by the grid, its filter applied, which a chart without a computation draws.
   */
  rows: () => Cell[][]
  /**
   * Every row, whose numbers the refusals of the engine give.
   */
  raw: () => Cell[][]
  /**
   * Engine that holds these rows.
   */
  engine: Pick<PivotClient, 'compute'>
}

/**
 * Name of the measure that counts the rows, whatever they hold.
 */
export const ROWS = '*'

/**
 * Computations of a chart, and the aggregate of each one.
 */
const AGGREGATES = {
  sum: 'sum',
  avg: 'avg',
  count: 'count',
  min: 'min',
  max: 'max',
} as const satisfies Record<string, PivotMeasure['aggregate']>

/**
 * Message of the refusals of the engine that a cell of the result explains.
 */
const REFUSALS: Partial<Record<string, MessageCode>> = {
  invalid_number: 'value-number',
  too_large: 'value-number',
  invalid_date: 'value-date',
}

/**
 * Precision of each period of a chart.
 */
const UNITS: Record<Period, DateUnit> = {
  century: 'century',
  decade: 'decade',
  year: 'year',
  'half-year': 'half',
  quarter: 'quarter',
  month: 'month',
  week: 'week',
  day: 'date',
  hour: 'hour',
  minute: 'minute',
  second: 'second',
  millisecond: 'millisecond',
  microsecond: 'microsecond',
}

/**
 * Precision of each part of a date.
 */
const PARTS: Record<DatePart, DatePrecision> = {
  quarter: 'part_quarter',
  month: 'part_month',
  week: 'part_week',
  'day-of-month': 'part_monthday',
  'day-of-week': 'part_weekday',
  hour: 'part_hour',
  minute: 'part_minute',
  second: 'part_second',
}

/**
 * Largest end of a window, that of the whole table: the engine reads no further than its lines and
 * its columns.
 */
const WHOLE: [number, number] = [0, 0xffff_ffff]

/**
 * Source of the figures of a result.
 *
 * @param result Result, read at each question.
 */
export function pivotSource(result: ChartResult): DataSource {
  return {
    capabilities: {
      computes: Object.keys(AGGREGATES),
      periods: Object.keys(UNITS) as Period[],
      intervals: true,
      parts: Object.keys(PARTS) as DatePart[],
      bins: true,
    },
    async read(query, signal) {
      if (query.measures.every(({ compute }) => compute === undefined)) {
        return dataSource(columnsOf(result, query)).read(query, signal)
      }
      const question = new Question(result, query)
      const table = await question.ask(result.engine).catch((error: unknown) => {
        throw refusalOf(result, error)
      })
      signal.throwIfAborted()
      return question.answer(table)
    },
  }
}

/**
 * Refusal of the engine as an error of the chart, which names the cell refused.
 *
 * @param result Result.
 * @param error What the engine threw.
 */
function refusalOf({ names, raw }: ChartResult, error: unknown): unknown {
  if (!(error instanceof PivotError)) {
    return error
  }
  const { kind, column = -1, row = -1 } = error.failure
  const code = REFUSALS[kind]
  const field = names[column]
  if (code === undefined || field === undefined) {
    return error
  }
  return new ChartError(code, { field, row: row + 1, given: `"${raw()[row]?.[column] ?? '?'}"` })
}

/**
 * Do the values of a column of this family read as numbers?
 *
 * @param family Family of the type of the column.
 */
export function isNumeric(family: TypeFamily | undefined): boolean {
  return ['integer', 'decimal', 'float', 'year'].includes(family ?? '')
}

/**
 * Value of a cell for a chart: a number for a column of numbers, its text otherwise.
 *
 * @param cell Cell, or label of the engine.
 * @param numeric Does the column hold numbers?
 */
function valueOf(cell: Cell, numeric: boolean): Value {
  const number = numeric && cell !== null ? Number(cell) : NaN
  // What is no number stays as it is, for the chart to name it in its refusal.
  return Number.isFinite(number) ? number : cell
}

/**
 * Index of a column of the result.
 *
 * @param names Names of the columns.
 * @param field Name asked.
 * @throws ChartError When the result has no such column.
 */
function indexOf(names: string[], field: string): number {
  const index = names.indexOf(field)
  if (index === -1) {
    throw new ChartError('column-unknown', { field, known: names.join(', ') })
  }
  return index
}

/**
 * Columns of the result that a question reads, as they are.
 *
 * @param result Result.
 * @param query Question.
 */
function columnsOf({ names, types, rows }: ChartResult, query: DataQuery): Record<string, Value[]> {
  const cells = rows()
  const fields = new Set([...query.groups, ...query.measures].map(({ field }) => field))
  return Object.fromEntries(
    [...fields].map((field) => {
      const index = indexOf(names, field)
      const numeric = isNumeric(types[index]?.family)
      return [field, cells.map((row) => valueOf(row[index] ?? null, numeric))]
    }),
  )
}

/**
 * Does a group cut dates, whose missing ones it leaves out?
 *
 * @param group Group.
 */
function isDated({ period, part, type }: Dimension): boolean {
  return period !== undefined || part !== undefined || type === 'date'
}

/**
 * Does a group show its periods or its classes without a row?
 *
 * @param group Group.
 */
function isFilled({ period, part, bins }: Dimension): boolean {
  return period !== undefined || part !== undefined || (bins !== undefined && bins.empty !== 'omit')
}

/**
 * Text of a number, without an exponent, as the engine reads it.
 *
 * @param number Number.
 */
function plain(number: number): string {
  return number.toLocaleString('en-US', { useGrouping: false, maximumFractionDigits: 20 })
}

/**
 * Classes of a group for the engine.
 *
 * @param bins Classes asked.
 */
function classesOf({ width, count = DEFAULT_CLASSES, min, max }: Bins): PivotClasses {
  return {
    ...(width === undefined ? { count } : { width: plain(width) }),
    ...(min === undefined ? {} : { min: plain(min) }),
    ...(max === undefined ? {} : { max: plain(max) }),
  }
}

/**
 * Bounds of a class, `null` for the rows out of the bounds given: `10 – 20`, `> 100`.
 *
 * @param label Label of the engine.
 */
function boundsOf(label: string): Bin | null {
  const [from, to] = label.split(' – ').map(Number)
  return from === undefined || to === undefined ? null : { from, to }
}

/**
 * Reasons why rows are left out, in the order they are told.
 */
const LEFT_OUT = ['date-missing', 'number-missing', 'bins-beyond-bounds'] as const

/**
 * Reason why the rows of a group are left out, `null` when they are drawn.
 *
 * @param label Label of the group.
 * @param group Group.
 */
function reasonOf(label: Cell, group: Dimension): (typeof LEFT_OUT)[number] | null {
  if (group.bins !== undefined) {
    return label === null
      ? 'number-missing'
      : boundsOf(label) === null
        ? 'bins-beyond-bounds'
        : null
  }
  return label === null && isDated(group) ? 'date-missing' : null
}

/**
 * A line of the answer: the label of each group, and where its figures stand in the window.
 */
interface Figures {
  /**
   * Label of each group, in the order of the question.
   */
  labels: Cell[]
  /**
   * Values of its measures, `null` when no row falls into it.
   */
  values: PivotValue[] | null
}

/**
 * Columns of the window that belong to one node: one per measure.
 */
interface Node {
  /**
   * Label of each group after the first one.
   */
  labels: Cell[]
  /**
   * Position of its columns in the window, one per measure.
   */
  columns: number[]
}

/**
 * A question put to the engine, and its answer read back.
 */
class Question {
  private readonly names: string[]
  private readonly types: ColumnTypeInfo[]
  private readonly rows: () => Cell[][]
  private readonly query: DataQuery

  /**
   * Measures asked: those of the question, then `COUNT(*)` to tell the rows left out, then the
   * first and the last dates of X.
   */
  private readonly measures: PivotMeasure[]

  /**
   * @param result Result.
   * @param query Question, with a computation for each measure.
   * @throws ChartError On a column the result does not have.
   */
  constructor({ names, types, rows }: ChartResult, query: DataQuery) {
    this.names = names
    this.types = types
    this.rows = rows
    this.query = query
    const [x] = query.groups
    this.measures = query.measures.map(({ field, compute }) =>
      field === ROWS
        ? { aggregate: 'count_star', column: 0 }
        : {
            aggregate: AGGREGATES[compute as keyof typeof AGGREGATES],
            column: indexOf(names, field),
          },
    )
    this.measures.push({ aggregate: 'count_star', column: 0 })
    if (x !== undefined && isDated(x)) {
      const column = indexOf(names, x.field)
      this.measures.push({ aggregate: 'min', column }, { aggregate: 'max', column })
    }
  }

  /**
   * Level of a group for the engine.
   *
   * @param group Group.
   */
  private level({ field, period, part, bins }: Dimension): PivotRequestLevel {
    const column = indexOf(this.names, field)
    if (bins !== undefined) {
      return { column, precision: classesOf(bins) }
    }
    if (part !== undefined) {
      return { column, precision: PARTS[part] }
    }
    if (period === undefined) {
      return { column, precision: 'none' }
    }
    return {
      column,
      precision:
        typeof period === 'string' ? UNITS[period] : { ...period, unit: UNITS[period.unit] },
    }
  }

  /**
   * Asks the engine for the whole table: X in the rows, with its periods without a row, the other
   * groups in the columns, and the grand totals.
   *
   * @param engine Engine.
   */
  ask(engine: ChartResult['engine']): Promise<PivotTable> {
    const [x, ...others] = this.query.groups
    const rows = x === undefined ? [] : [this.level(x)]
    if (x !== undefined && isFilled(x)) {
      rows[0]!.empty = { value: 'default', ...x.extent }
    }
    return engine.compute(
      {
        rows,
        columns: others.map((group) => this.level(group)),
        measures: this.measures,
        filters: [],
      },
      LABEL_ORDER,
      {
        form: 'compact',
        rows: { grandTotal: true, subtotals: [] },
        columns: { grandTotal: true, subtotals: others.map(() => false) },
      },
      [],
      { lines: WHOLE, columns: WHOLE },
    )
  }

  /**
   * Reads the table as the answer to the question.
   *
   * @param table Table of the engine, with its whole window.
   */
  answer(table: PivotTable): ChartTable {
    const window = table.window!.content
    const { groups, measures } = this.query
    const [x] = groups
    const filled = x !== undefined && isFilled(x) && table.shape.unfilled !== true
    const { figures, leftOut } = this.figures(window, filled)
    const absent = figures.flatMap(({ values }, row) => (values === null ? [row] : []))
    const extent = this.extent(window)
    const notes = [
      ...LEFT_OUT.map((code) => ({ code, count: leftOut.get(code) ?? 0 })).filter(
        ({ count }) => count > 0,
      ),
      ...(table.shape.unfilled === true ? [{ code: 'periods-not-filled', count: 1 }] : []),
    ]
    return {
      columns: [
        ...groups.map((group, index) =>
          this.groupColumn(
            group,
            figures.map(({ labels }) => labels[index] ?? null),
          ),
        ),
        ...measures.map(({ field, compute, label }, index): ChartColumn => {
          // Nothing sold makes 0, but there is no average of nothing.
          const nothing = compute === 'sum' || compute === 'count' ? 0 : null
          return {
            name: label ?? `${compute}(${field})`,
            type: 'number',
            values: figures.map(({ values }) =>
              values === null ? nothing : this.number(values[index] ?? null, field),
            ),
          }
        }),
      ],
      ...(absent.length > 0 ? { empty: absent } : {}),
      ...(extent === null ? {} : { extent }),
      ...(x?.bins === undefined
        ? {}
        : { bins: figures.map(({ labels }) => boundsOf(labels[0] ?? '') as Bin) }),
      ...(notes.length > 0 ? { notes } : {}),
    }
  }

  /**
   * Lines of the answer, X first, and the number of rows left out, by reason.
   *
   * @param window Whole table.
   * @param filled Is every period of X there, with a value for each series?
   */
  private figures(
    window: PivotWindow,
    filled: boolean,
  ): { figures: Figures[]; leftOut: Map<string, number> } {
    const [x, ...others] = this.query.groups
    const lines = this.inOrder(
      window.lines.flatMap((line, index) =>
        line.depth === (x === undefined ? 0 : 1) ? [{ line, cells: window.cells[index]! }] : [],
      ),
      x === undefined ? [] : [x],
      ({ line }) => [line.label],
    )
    const nodes = this.inOrder(
      nodesOf(window.columns, others.length),
      others,
      ({ labels }) => labels,
    )
    const count = this.query.measures.length
    const leftOut = new Map<string, number>()
    const seen = new Set<Node>()
    const read = lines.map(({ line, cells }) => ({
      line,
      nodes: nodes.map((node) => {
        const label = labelsOf(line, x)
        const labels = [...label, ...node.labels]
        const values = node.columns.map((column) => cells[column] ?? null)
        const empty = line.absent === true || values[count] === false
        const [reason = null] = labels
          .map((text, group) => reasonOf(text, this.query.groups[group]!))
          .filter((one) => one !== null)
        if (reason !== null && !empty) {
          leftOut.set(reason, (leftOut.get(reason) ?? 0) + Number(values[count]))
        } else if (!empty) {
          seen.add(node)
        }
        return { node, labels, reason, values: empty ? null : values }
      }),
    }))
    const figures = read.flatMap((line) =>
      line.nodes.filter(
        ({ node, reason, values }) =>
          reason === null && seen.has(node) && (filled || values !== null),
      ),
    )
    return { figures, leftOut }
  }

  /**
   * Puts the texts of some groups in the order of the rows; the others keep that of the engine, a
   * missing value last.
   *
   * @param items Lines, or nodes of the columns.
   * @param groups Groups they belong to.
   * @param labelsOfItem Label of an item in each of these groups.
   */
  private inOrder<T>(items: T[], groups: Dimension[], labelsOfItem: (item: T) => Cell[]): T[] {
    const ranks = groups.map((group, level) => {
      const labels = new Set(items.map((item) => labelsOfItem(item)[level] ?? null))
      return this.isText(group)
        ? firstRows(this.rows(), indexOf(this.names, group.field), labels)
        : new Map([...labels].map((label, rank) => [label, label === null ? Infinity : rank]))
    })
    const placesOf = (item: T) =>
      labelsOfItem(item).map((label, level) => ranks[level]?.get(label ?? null) ?? Infinity)
    return items
      .map((item) => ({ item, places: placesOf(item) }))
      .toSorted((a, b) => {
        const level = a.places.findIndex((place, index) => place !== b.places[index])
        return level === -1 ? 0 : a.places[level]! < b.places[level]! ? -1 : 1
      })
      .map(({ item }) => item)
  }

  /**
   * Is a group one of texts, taken as they are?
   *
   * @param group Group.
   */
  private isText(group: Dimension): boolean {
    const { family } = this.types[indexOf(this.names, group.field)] ?? {}
    return !isDated(group) && group.bins === undefined && !isNumeric(family)
  }

  /**
   * First and last dates of X, a bound given taking the place of the one read; `null` without any.
   *
   * @param window Whole table, whose last line and last columns are the grand total.
   */
  private extent(window: PivotWindow): { from: string; to: string } | null {
    const [x] = this.query.groups
    if (x === undefined || !isDated(x)) {
      return null
    }
    const total = window.cells[window.lines.findIndex(({ depth }) => depth === 0)] ?? []
    const read = (measure: number) =>
      total[
        window.columns.findIndex(({ path, measure: at }) => path.length === 0 && at === measure)
      ]
    const from = x.extent?.from ?? read(this.measures.length - 2)
    const to = x.extent?.to ?? read(this.measures.length - 1)
    return typeof from === 'string' && typeof to === 'string' ? { from, to } : null
  }

  /**
   * Column of a group: names of the periods in the form of Abscisse, numbers, or texts.
   *
   * @param group Group.
   * @param labels Labels of the engine.
   */
  private groupColumn(group: Dimension, labels: Cell[]): ChartColumn {
    const name = group.label ?? group.field
    const { period, part, bins, type } = group
    if (bins !== undefined) {
      return { name, type: 'number', values: labels.map((label) => boundsOf(label ?? '')!.from) }
    }
    if (period !== undefined) {
      const unit = typeof period === 'string' ? period : period.unit
      return { name, type: type ?? 'date', values: periodNames(labels, unit) }
    }
    const numeric =
      part !== undefined || isNumeric(this.types[indexOf(this.names, group.field)]?.family)
    return {
      name,
      type: part !== undefined ? 'number' : (type ?? (numeric ? 'number' : 'text')),
      values: labels.map((label) => valueOf(label, numeric)),
    }
  }

  /**
   * Number of a figure.
   *
   * @param value Value of the engine.
   * @param field Column of the measure.
   * @throws ChartError On the lowest or the highest of a column that holds no numbers.
   */
  private number(value: PivotValue, field: string): number | null {
    if (value === null || value === false) {
      return null
    }
    const number = Number(value)
    if (!Number.isFinite(number)) {
      throw new ChartError('value-number', { field, row: 0, given: `"${value}"` })
    }
    return number
  }
}

/**
 * First row of each value of a column, read no further than the last one found.
 *
 * @param rows Rows.
 * @param column Index of the column.
 * @param values Values looked for.
 */
function firstRows(
  rows: Cell[][],
  column: number,
  values: ReadonlySet<Cell>,
): ReadonlyMap<Cell, number> {
  const first = new Map<Cell, number>()
  for (let row = 0; row < rows.length && first.size < values.size; row++) {
    const value = rows[row]![column] ?? null
    if (!first.has(value) && values.has(value)) {
      first.set(value, row)
    }
  }
  return first
}

/**
 * Label of X on a line, none for a question without groups.
 *
 * @param line Line of the table.
 * @param x First group.
 */
function labelsOf(line: PivotLine, x: Dimension | undefined): Cell[] {
  return x === undefined ? [] : [line.label]
}

/**
 * Nodes of the columns at the finest level, each with its columns of values.
 *
 * @param columns Columns of the window.
 * @param levels Number of levels of the columns.
 */
function nodesOf(columns: PivotColumn[], levels: number): Node[] {
  const nodes = new Map<number, Node>()
  columns.forEach(({ node, path }, index) => {
    if (path.length !== levels) {
      return
    }
    const known = nodes.get(node)
    if (known === undefined) {
      nodes.set(node, { labels: path.map(([, value]) => value), columns: [index] })
    } else {
      known.columns.push(index)
    }
  })
  return [...nodes.values()]
}
