import { describe, expect, it } from 'vitest'

import type { DatePart, Period, Interval } from '../src/contracts/spec'
import { type Instant, readInstant } from '../src/dates/instant'
import { partOf } from '../src/dates/parts'
import { PERIODS, intervalsOf } from '../src/dates/intervals'

const read = (text: string) => readInstant(text) as Instant

/**
 * Name of the interval of a date.
 */
function sliceOf(text: string, step: Period | Interval): string {
  const intervals = intervalsOf(step)
  return intervals.nameOf(intervals.indexOf(read(text)))
}

describe('dates', () => {
  it.each([
    '2026',
    '2026-01',
    '2026-01-04',
    '2026-01-04 10:27',
    '2026-01-04T10:27:31',
    '2026-01-04 10:27:31.123456789',
    '2026-01-04T10:27:31Z',
    '2026-01-04 10:27:31.5+02:00',
    '2026-01-04 10:27:31+02',
    '2024-02-29',
    '0001-01-01',
    '9999-12-31',
  ])('reads %s', (text) => expect(readInstant(text)).not.toBeNull())

  it.each([
    '',
    '04/01/2026',
    '2026-1-4',
    '2026-02-30',
    '2025-02-29',
    '2026-13-01',
    '2026-00-10',
    '0000-01-01',
    '2026-01-04 25:00:00',
    '2026-01-04 10:60',
    'infinity',
    '-0044-03-15',
  ])('refuses %s', (text) => expect(readInstant(text)).toBeNull())

  it('leaves the time zone out, and never moves a row to another day', () => {
    expect(sliceOf('2026-01-01T00:30:00+02:00', 'day')).toBe('2026-01-01')
  })
})

describe('periods', () => {
  it.each<[Period, string]>([
    ['century', '20XX'],
    ['decade', '202X'],
    ['year', '2026'],
    ['half-year', '2026-H2'],
    ['quarter', '2026-Q3'],
    ['month', '2026-08'],
    ['week', '2026-W32'],
    ['day', '2026-08-09'],
    ['hour', '2026-08-09T10'],
    ['minute', '2026-08-09T10:27'],
    ['second', '2026-08-09T10:27:31'],
    ['millisecond', '2026-08-09T10:27:31.123'],
    ['microsecond', '2026-08-09T10:27:31.123456'],
  ])('names a %s', (period, name) => {
    expect(sliceOf('2026-08-09 10:27:31.123456', period)).toBe(name)
  })

  it('gives an ISO week the year of its Thursday', () => {
    expect(sliceOf('2027-01-01', 'week')).toBe('2026-W53')
    expect(sliceOf('2024-12-30', 'week')).toBe('2025-W01')
  })

  it('starts a century at a year in 00, as date_trunc does in DuckDB', () => {
    expect(sliceOf('2000-06-01', 'century')).toBe('20XX')
    expect(sliceOf('1999-12-31', 'century')).toBe('19XX')
  })

  it.each(PERIODS)('puts the names of a %s in the order of time', (period) => {
    const intervals = intervalsOf(period)
    const first = intervals.indexOf(read('1999-12-31 23:59:59.999990'))
    const names = Array.from({ length: 30 }, (_, index) => intervals.nameOf(first + index))
    expect(names.toSorted()).toEqual(names)
    expect(new Set(names).size).toBe(30)
  })

  it.each(PERIODS)('finds the interval of a %s back from its start', (period) => {
    const intervals = intervalsOf(period)
    for (const date of ['0001-01-01', '1582-10-10', '1969-12-31 23:59:59.9', '9999-12-31']) {
      const index = intervals.indexOf(read(date))
      const start = intervals.startOf(index)
      if (date !== '0001-01-01') expect(intervals.indexOf(start)).toBe(index)
      expect(start.day).toBeLessThanOrEqual(read(date).day)
    }
  })
})

describe('intervals', () => {
  // Measured on DuckDB 2.0.1: docs/reference/SQL-COMPARISON.md, section 3.24.
  it.each<[number, Period, string, string]>([
    [10, 'minute', '2026-01-04 10:27:31', '2026-01-04T10:20'],
    [7, 'minute', '2026-01-04 10:27:31', '2026-01-04T10:21'],
    [5, 'hour', '2026-01-04 10:27:31', '2026-01-04T08'],
    [7, 'microsecond', '2026-01-04 10:27:31.123456', '2026-01-04T10:27:31.123453'],
    [10, 'minute', '1969-12-31 23:55:00', '1969-12-31T23:50'],
    [5, 'day', '2026-01-04', '2026-01-01'],
    [5, 'day', '1999-04-15', '1999-04-13'],
    [7, 'day', '1500-02-28', '1500-02-26'],
    [2, 'week', '2026-01-04', '2026-W01'],
    [5, 'month', '2026-04-15', '2026-04'],
    [5, 'month', '1999-04-15', '1999-03'],
    [5, 'year', '2026-04-15', '2025'],
  ])('cuts every %i %s as time_bucket does: %s', (every, unit, date, name) => {
    expect(sliceOf(date, { every, unit })).toBe(name)
  })

  it('counts from an origin given, of which months keep the month alone', () => {
    expect(sliceOf('2026-01-04', { every: 3, unit: 'day', origin: '2026-01-02' })).toBe(
      '2026-01-02',
    )
    expect(sliceOf('2026-04-05', { every: 3, unit: 'month', origin: '2026-01-10' })).toBe('2026-04')
  })

  it('names an interval that does not start with its unit by a shorter one', () => {
    expect(sliceOf('2026-04-05', { every: 1, unit: 'half-year', origin: '2026-03-01' })).toBe(
      '2026-03',
    )
    expect(sliceOf('2026-01-04', { every: 1, unit: 'week', origin: '2026-01-01' })).toBe(
      '2026-01-01',
    )
    expect(sliceOf('2026-01-04 05:00', { every: 1, unit: 'day', origin: '2026-01-01 06:00' })).toBe(
      '2026-01-03T06',
    )
  })
})

describe('parts', () => {
  it.each<[DatePart, number]>([
    ['quarter', 3],
    ['month', 8],
    ['week', 32],
    ['day-of-month', 9],
    ['day-of-week', 7],
    ['hour', 10],
    ['minute', 27],
    ['second', 31],
  ])('reads the %s', (part, value) => {
    expect(partOf(read('2026-08-09 10:27:31'), part)).toBe(value)
  })
})
