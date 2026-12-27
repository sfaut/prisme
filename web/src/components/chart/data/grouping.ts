/**
 * Grouping of the dates of a chart: by period, in the order of time, or by part, all years
 * together. Without a choice, the period follows the time that the rows cover.
 */

import type { DatePart, Period } from 'abscisse'

import type { Cell } from '@/api/querySession/state'

/**
 * Periods offered, the hours and below for the dates with a time alone.
 */
export const PERIODS = [
  'decade',
  'year',
  'half-year',
  'quarter',
  'month',
  'week',
  'day',
  'hour',
  'minute',
  'second',
] as const satisfies readonly Period[]

/**
 * Parts of a date offered.
 */
export const PARTS = [
  'quarter',
  'month',
  'week',
  'day-of-month',
  'day-of-week',
  'hour',
] as const satisfies readonly DatePart[]

/**
 * Units that need a time.
 */
const TIMED: readonly string[] = ['hour', 'minute', 'second']

/**
 * A grouping, as it is saved: a period, a part, or the dates as they are.
 */
export type Grouping = (typeof PERIODS)[number] | `part:${(typeof PARTS)[number]}` | 'none'

/**
 * Groupings offered for a column.
 *
 * @param timed Have its dates a time?
 */
export function groupingsFor(timed: boolean): Grouping[] {
  const fits = (unit: string) => timed || !TIMED.includes(unit)
  return [
    ...PERIODS.filter(fits),
    ...PARTS.filter(fits).map((part) => `part:${part}` as const),
    'none',
  ]
}

/**
 * Does a grouping put all the years together?
 *
 * @param grouping Grouping.
 */
export function isPart(grouping: string): grouping is `part:${(typeof PARTS)[number]}` {
  return grouping.startsWith('part:')
}

/**
 * Longest time of each period proposed, in days: beyond it, the next one is proposed.
 */
const LONGEST: readonly (readonly [days: number, period: Grouping])[] = [
  [1 / 24, 'minute'],
  [3, 'hour'],
  [92, 'day'],
  [3 * 366, 'month'],
  [10 * 366, 'quarter'],
]

/**
 * First and last dates of the rows received so far, read once each: a reception does not start
 * again from the first row.
 */
export class DateExtent {
  private read = 0
  private first: string | null = null
  private last: string | null = null

  /**
   * @param rows Rows of the result, which grow during the reception.
   * @param column Index of the column of dates.
   */
  constructor(
    private readonly rows: readonly Cell[][],
    readonly column: number,
  ) {}

  /**
   * Reads the rows received since, and gives the period that suits the time covered.
   *
   * @param timed Have the dates a time?
   */
  period(timed: boolean): Grouping {
    for (; this.read < this.rows.length; this.read++) {
      const date = this.rows[this.read]![this.column]
      // Dates of one form are in the order of their texts; an infinite one, or one before our era,
      // says nothing of the time covered.
      if (typeof date !== 'string' || !/^\d{4}-/.test(date) || date.endsWith('BC')) {
        continue
      }
      if (this.first === null || date < this.first) this.first = date
      if (this.last === null || date > this.last) this.last = date
    }
    const instant = (date: string | null) =>
      Date.parse(`${(date ?? '').slice(0, 19).replace(' ', 'T').padEnd(19, 'T00:00:00')}Z`)
    const days = (instant(this.last) - instant(this.first)) / 86_400_000
    const [, found = 'year'] = Number.isNaN(days)
      ? [0, 'month' as const]
      : (LONGEST.find(([longest]) => days <= longest) ?? [])
    return !timed && TIMED.includes(found) ? 'day' : found
  }
}
