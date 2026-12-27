/**
 * Groups of a column: each row gets the number of its group, and the groups their order. A text
 * comes in the order of the data, a number or a date from the lowest to the highest.
 */

import type { NumberClass, Value } from '../contracts/data'
import type { Bins, Dimension } from '../contracts/spec'
import { readInstant } from '../dates/instant'
import { partOf, valuesOf } from '../dates/parts'
import { slicingOf } from '../dates/slices'
import { ChartError, nameOf } from '../messages'
import { classingOf } from './classes'
import { readNumbers } from './values'

/**
 * Number of the group of a row left out: its date is missing, its number is, or its number is out
 * of the bounds of the classes.
 */
export const LEFT_OUT = -1
export const WITHOUT_NUMBER = -2
export const BEYOND = -3

/**
 * Most periods added for want of data: beyond, a period too short for the time covered would fill
 * the memory without being readable.
 */
const MOST_PERIODS = 100_000

/**
 * The groups of a column.
 */
export interface Groups {
  /**
   * Number of the group of each row, negative for a row left out.
   */
  codes: number[]

  /**
   * Names of the groups, in their order.
   */
  names: Value[]

  /**
   * Type of the names.
   */
  type: 'number' | 'date' | 'text'

  /**
   * Bounds of each group, when they are classes.
   */
  classes?: NumberClass[]

  /**
   * Whether every period of the time covered, or every class, is there, those without data included.
   */
  filled: boolean

  /**
   * First and last dates of the data, or those given; `null` without a date.
   */
  extent: { from: string; to: string } | null

  /**
   * Whether periods without data are missing, too many to be added.
   */
  overflow: boolean
}

/**
 * Groups the rows by the values of a column, by period or by part of its dates, by class of its
 * numbers.
 *
 * @param values Values of the column.
 * @param group How to group them.
 * @throws ChartError On a value that is not a date, where a date is asked.
 */
export function groupBy(values: readonly Value[], group: Dimension): Groups {
  if (group.bins !== undefined) return groupClasses(values, group.field, group.bins)
  if (group.step !== undefined || group.part !== undefined) return groupDates(values, group)
  const plain = groupValues(values, group)
  return group.type === 'date' ? { ...plain, extent: extentOf(values, group) } : plain
}

/**
 * The first and the last dates of a column, a bound given taking the place of one read.
 *
 * @param values Values of the column.
 * @param group How they are grouped.
 * @throws ChartError On a value that is not a date.
 */
export function extentOf(values: readonly Value[], group: Dimension): Groups['extent'] {
  const { from, to } = group.extent ?? {}
  let [first, last]: [Value, Value] = [null, null]
  let [lowest, highest] = [Infinity, -Infinity]
  values.forEach((value, row) => {
    if (value === null) return
    const order = orderOf(value, group.field, row)
    if (order < lowest) [first, lowest] = [value, order]
    if (order > highest) [last, highest] = [value, order]
  })
  const [start, end] = [from ?? first, to ?? last]
  return start === null || end === null ? null : { from: String(start), to: String(end) }
}

/**
 * Groups by the values themselves.
 *
 * @param values Values of the column.
 * @param group How to group them.
 */
function groupValues(values: readonly Value[], group: Dimension): Groups {
  const found = new Map<Value, number>()
  const codes = values.map((value) => {
    if (value === null && group.type === 'date') return LEFT_OUT
    const known = found.get(value)
    if (known !== undefined) return known
    found.set(value, found.size)
    return found.size - 1
  })
  const names = [...found.keys()]
  const numbers =
    names.some((name) => name !== null) && names.every((name) => typeof name !== 'string')
  const type = group.type ?? (numbers ? 'number' : 'text')
  const sorted = type === 'text' ? names : sortNames(names, type, group.field)
  const rank = new Map(sorted.map((name, index) => [name, index]))
  const moved = names.map((name) => rank.get(name) as number)
  return {
    codes: codes.map((code) => (code === LEFT_OUT ? code : (moved[code] as number))),
    names: sorted,
    type,
    filled: false,
    extent: null,
    overflow: false,
  }
}

/**
 * Puts numbers or dates in order, a missing value last.
 *
 * @param names Values, each once.
 * @param type Their type.
 * @param field Their column.
 */
function sortNames(names: Value[], type: 'number' | 'date', field: string): Value[] {
  const keys = new Map(
    names.map((name) => [
      name,
      name === null ? Infinity : type === 'number' ? Number(name) : orderOf(name, field),
    ]),
  )
  return names.toSorted((a, b) => (keys.get(a) as number) - (keys.get(b) as number))
}

/**
 * Place of a date in time: its days, and the share of the day gone.
 *
 * @param value Text of the date.
 * @param field Its column.
 * @param row Its row, when it is known.
 */
function orderOf(value: number | string, field: string, row?: number): number {
  const { day, micros } = instantOf(value, field, row ?? 0)
  return day + micros / 86_400_000_000
}

/**
 * Reads a date of the data.
 *
 * @param value Value read.
 * @param field Its column.
 * @param row Its row.
 * @throws ChartError When it is not a date.
 */
function instantOf(value: number | string, field: string, row: number) {
  const instant = typeof value === 'string' ? readInstant(value) : null
  if (instant === null) throw new ChartError('value-date', { field, row, given: nameOf(value) })
  return instant
}

/**
 * Groups dates by period, by free slice or by part. A text read once is not read again: a result
 * holds few distinct dates beside its rows.
 *
 * @param values Values of the column.
 * @param group How to group them.
 */
function groupDates(values: readonly Value[], group: Dimension): Groups {
  const slicing = group.step === undefined ? null : slicingOf(group.step)
  const { part = 'month' } = group
  const read = new Map<Value, number>()
  const indexes = values.map((value, row) => {
    if (value === null) return null
    const known = read.get(value)
    if (known !== undefined) return known
    const instant = instantOf(value, group.field, row)
    const index = slicing === null ? partOf(instant, part) : slicing.indexOf(instant)
    read.set(value, index)
    return index
  })
  const found = [...new Set(read.values())].toSorted((a, b) => a - b)
  const extent = extentOf([...read.keys()], group)
  const every =
    slicing === null
      ? valuesOf(part)
      : periodsBetween(found, extent, (text) => slicing.indexOf(instantOf(text, group.field, 0)))
  const all = found.length === 0 ? [] : every === null ? found : mergeSorted(found, every)
  const rank = new Map(all.map((index, position) => [index, position]))
  return {
    codes: indexes.map((index) => (index === null ? LEFT_OUT : (rank.get(index) as number))),
    names: slicing === null ? all : all.map((index) => slicing.nameOf(index)),
    type: slicing === null ? 'number' : 'date',
    filled: every !== null,
    extent,
    overflow: every === null,
  }
}

/**
 * Groups numbers by class.
 *
 * @param values Values of the column.
 * @param field Its name.
 * @param bins Classes asked.
 * @throws ChartError On a value that is not a number.
 */
function groupClasses(values: readonly Value[], field: string, bins: Bins): Groups {
  const numbers = readNumbers(values, field)
  const { min = -Infinity, max = Infinity } = bins
  const classing = classingOf(
    numbers.filter((number) => number !== null),
    bins,
  )
  const indexes = numbers.map((number) => {
    if (number === null) return WITHOUT_NUMBER
    return number < min || number > max ? BEYOND : { index: classing.indexOf(number) }
  })
  const own = indexes.flatMap((one) => (typeof one === 'number' ? [] : [one.index]))
  const found = [...new Set(own)].toSorted((a, b) => a - b)
  const first = classing.first ?? (found[0] as number)
  const last = classing.last ?? (found.at(-1) as number)
  const filled = bins.empty !== 'omit' && found.length > 0
  const overflow = filled && last - first >= MOST_PERIODS
  const all =
    filled && !overflow ? Array.from({ length: last - first + 1 }, (_, at) => first + at) : found
  const rank = new Map(all.map((index, position) => [index, position]))
  const classes = all.map((index) => classing.classOf(index))
  return {
    codes: indexes.map((one) => (typeof one === 'number' ? one : (rank.get(one.index) as number))),
    names: classes.map(({ from }) => from),
    classes,
    type: 'number',
    filled: filled && !overflow,
    extent: null,
    overflow,
  }
}

/**
 * Every period of the time covered, `null` when there are too many.
 *
 * @param found Periods with data, in order.
 * @param extent Time covered.
 * @param indexOf Number of the period of a date.
 */
function periodsBetween(
  found: readonly number[],
  extent: Groups['extent'],
  indexOf: (text: string) => number,
): number[] | null {
  if (extent === null || found.length === 0) return []
  const first = Math.min(found[0] as number, indexOf(extent.from))
  const last = Math.max(found.at(-1) as number, indexOf(extent.to))
  const count = last - first + 1
  return count > MOST_PERIODS ? null : Array.from({ length: count }, (_, index) => first + index)
}

/**
 * Puts two lists of numbers together, in order and without a double.
 *
 * @param some First list.
 * @param others Second list.
 */
function mergeSorted(some: readonly number[], others: readonly number[]): number[] {
  return [...new Set([...some, ...others])].toSorted((a, b) => a - b)
}
