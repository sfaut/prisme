/**
 * What is written along an axis of dates, on two rows: the months, quarters or days, then the year
 * they belong to (the month and the year for days). The year is never lost, whatever the
 * grouping. The dates written are the closest together that fit.
 */

import type { ValueFormat } from '../contracts/chart'
import type { Period } from '../contracts/spec'
import { DAY } from '../dates/instant'
import { parentOf, readName } from '../dates/names'
import { PERIODS, type Intervals, intervalsOf } from '../dates/intervals'
import type { TextMeasure } from './measure'
import { placeOf, type Placing } from './places'

/**
 * A date written on the axis.
 */
export interface DateTick {
  /**
   * Its position.
   */
  x: number
  text: string

  /**
   * Place where its longer period starts.
   */
  start: number

  /**
   * Name of the longer period under it, `''` without one.
   */
  parent: string
}

/**
 * A longer period, under its dates.
 */
export interface DateTier {
  text: string
  from: number
  to: number
}

/**
 * Least room between two texts of a row.
 */
export const MIN_GAP = 10

/**
 * Steps between two dates written, for the dates written to each unit, from the closest. The next
 * units follow, those of the months for days, the years for all.
 */
const STEPS: readonly (readonly [Period, readonly number[]])[] = [
  ['microsecond', [1, 10, 100]],
  ['millisecond', [1, 10, 100]],
  ['second', [1, 2, 5, 10, 15, 30]],
  ['minute', [1, 2, 5, 10, 15, 30]],
  ['hour', [1, 2, 3, 6, 12]],
  ['day', [1, 2, 7, 14]],
  ['week', [1, 2, 4]],
  ['month', [1, 2, 3, 6]],
  ['quarter', [1, 2]],
  ['half-year', [1]],
  ['year', [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000]],
  ['decade', [1, 2, 5, 10, 20, 50, 100, 200, 500]],
  ['century', [1, 2, 5, 10, 20, 50]],
]

/**
 * Units that only serve the dates written to them: no week under days, no quarter under months.
 */
const OWN: readonly Period[] = ['week', 'quarter', 'half-year', 'decade', 'century']

/**
 * Whether dates written to a unit can be told by another.
 *
 * @param period Unit of the dates written on the axis.
 * @param unit Finest unit of the data.
 */
function serves(period: Period, unit: Period): boolean {
  if (OWN.includes(period)) return period === unit
  const long = OWN.includes(unit) ? 'year' : unit
  return PERIODS.indexOf(period) <= PERIODS.indexOf(long)
}

/**
 * What the choice of the dates depends on.
 */
export interface DateAxis {
  placing: Extract<Placing, { kind: 'dates' }>

  /**
   * Names of the dates drawn, in order.
   */
  names: readonly string[]

  /**
   * Position of a place.
   */
  at(place: number): number

  /**
   * First and last positions of the figures.
   */
  range: readonly [number, number]

  /**
   * Room that a text takes along the axis.
   */
  room: TextMeasure

  /**
   * Width of a text of the lower row.
   */
  measure: TextMeasure
  field: string
  format: ValueFormat
}

/**
 * Chooses the dates to write, and the longer periods under them.
 *
 * @param calendar Dates drawn, and their room.
 */
export function placeDates(calendar: DateAxis): { ticks: DateTick[]; tiers: DateTier[] } {
  let last: DateTick[] = []
  for (const names of candidates(calendar)) {
    const ticks = names.map(({ name, place }) => ({
      x: calendar.at(place),
      start: startOf(name, place, calendar.placing),
      text: calendar.format(name, calendar.field, 'tick'),
      parent: parentOf(name),
    }))
    if (ticks.length === 0) continue
    last = ticks
    const tiers = tiersOf(ticks, calendar)
    if (fit(ticks, tiers, calendar)) return { ticks, tiers }
  }
  // Nothing fits, in a frame narrower than two dates: the first one alone is written.
  const ticks = last.slice(0, 1)
  return { ticks, tiers: tiersOf(ticks, calendar) }
}

/**
 * A date that can be written.
 */
interface Candidate {
  name: string
  place: number
}

/**
 * The lists of dates to try, from the closest together. Intervals of several units (10 days, 5
 * months) are named where they stand, one in two and so on; the others follow the calendar, on the
 * first of a month or on a Monday.
 *
 * @param calendar Dates drawn, and their room.
 */
function* candidates(calendar: DateAxis): Generator<Candidate[]> {
  const { placing, names, range } = calendar
  const { at, unit } = placing
  const most = Math.max(1, Math.floor((range[1] - range[0]) / MIN_GAP))
  const gap = gapOf(placing)
  // Intervals of 10 minutes or of 6 hours fall on the hours and the days: the calendar tells them.
  const round = gap !== null && DAY % gap === 0 && (at[0] as number) % gap === 0
  if (gap !== null && !(round && placeOf({ day: 1, micros: 0 }, unit) === DAY)) {
    for (let every = 1; every < at.length * 2; every += Math.max(1, Math.floor(every / 2))) {
      if (at.length / every > most) continue
      yield at.flatMap((place, index) =>
        index % every === 0 ? [{ name: names[index] as string, place }] : [],
      )
    }
    return
  }
  const [first, end] = [at[0] as number, at.at(-1) as number]
  for (const [period, counts] of STEPS) {
    if (!serves(period, unit)) continue
    for (const every of counts) {
      const intervals = intervalsOf({ every, unit: period })
      if (gap !== null && placeOf(intervals.startOf(1), unit) % gap !== 0) continue
      const list = datesBetween(intervals, first, end, unit, most)
      if (list !== null) yield list
    }
  }
  yield [{ name: names[0] as string, place: first }]
}

/**
 * Distance between two dates when it is always the same, and longer than their unit: intervals of
 * several units. `null` otherwise.
 *
 * @param placing Places of the dates.
 */
function gapOf({ at, unit }: DateAxis['placing']): number | null {
  const [first = 0, second = first] = at
  const gap = second - first
  const intervals = intervalsOf(unit)
  const one = placeOf(intervals.startOf(1), unit) - placeOf(intervals.startOf(0), unit)
  const even = at.every((place, index) => index === 0 || place - (at[index - 1] ?? 0) === gap)
  return gap > one && at.length > 2 && even ? gap : null
}

/**
 * Place where the longer period of a date starts: halfway between its first date and the one
 * before, which may not be written.
 *
 * @param name Name of the date.
 * @param place Its place.
 * @param placing Places of the dates.
 */
function startOf(name: string, place: number, placing: DateAxis['placing']): number {
  const intervals = intervalsOf(placing.unit)
  const one =
    placeOf(intervals.startOf(1), placing.unit) - placeOf(intervals.startOf(0), placing.unit)
  const own = place - (gapOf(placing) ?? one) / 2
  const parent = readName(parentOf(name))
  return parent === null ? own : Math.min(own, placeOf(parent.start, placing.unit) - one / 2)
}

/**
 * The intervals that start between two places, `null` when there are too many to be written.
 *
 * @param intervals Intervals.
 * @param first First place.
 * @param end Last place.
 * @param unit Finest unit of the dates.
 * @param most Most dates that the axis can hold.
 */
function datesBetween(
  intervals: Intervals,
  first: number,
  end: number,
  unit: Period,
  most: number,
): Candidate[] | null {
  const place = (index: number) => placeOf(intervals.startOf(index), unit)
  const length = Math.max(1, place(1) - place(0))
  if ((end - first) / length > most + 1) return null
  const list: Candidate[] = []
  // The length of a month varies: the count starts a little before, and ends where the dates do.
  let index = Math.floor((first - place(0)) / length)
  while (place(index) > first) index -= 1
  for (; place(index) <= end && list.length <= most + 2; index += 1) {
    if (place(index) < first) continue
    if (list.at(-1)?.place === place(index)) break
    list.push({ name: intervals.nameOf(index), place: place(index) })
  }
  return list
}

/**
 * The longer periods under the dates, each one from its start to that of the next.
 *
 * @param ticks Dates written.
 * @param calendar Their room.
 */
function tiersOf(ticks: readonly DateTick[], calendar: DateAxis): DateTier[] {
  const [start, end] = calendar.range
  const tiers: DateTier[] = []
  let parent = ''
  ticks.forEach((tick, index) => {
    if (tick.parent === '' || tick.parent === parent) return
    parent = tick.parent
    const from = index === 0 ? start : Math.max(start, calendar.at(tick.start))
    const previous = tiers.at(-1)
    if (previous !== undefined) previous.to = from
    tiers.push({ text: calendar.format(parent, calendar.field, 'tier'), from, to: end })
  })
  return tiers
}

/**
 * Whether two rows of texts fit: no date over the next, and each longer period under its dates.
 * The first and the last periods, whose dates may be few, are left out of the row when they do not
 * fit: their neighbour tells the year.
 *
 * @param ticks Dates.
 * @param tiers Longer periods.
 * @param calendar Their room.
 */
function fit(ticks: readonly DateTick[], tiers: readonly DateTier[], calendar: DateAxis): boolean {
  const rooms = ticks.map(({ text }) => calendar.room(text))
  const apart = ticks.every((tick, index) => {
    const before = ticks[index - 1]
    if (before === undefined) return true
    return tick.x - before.x >= ((rooms[index] ?? 0) + (rooms[index - 1] ?? 0)) / 2 + MIN_GAP
  })
  return apart && tiers.slice(1, -1).every((tier) => tierFits(tier, calendar.measure))
}

/**
 * Whether a longer period is as wide as its text.
 *
 * @param tier Longer period.
 * @param measure Measures a text.
 */
export function tierFits(tier: DateTier, measure: TextMeasure): boolean {
  return measure(tier.text) + 6 <= tier.to - tier.from
}
