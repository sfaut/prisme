/**
 * Texts of the values of a chart, in the language shown: numbers whole or shortened, with their
 * decimals and their currency (`docs/roadmaps/ABSCISSE.md`, decision 26), shares, dates and parts
 * of dates.
 *
 * Abscisse says where a value is written: an axis keeps as many decimals as its ticks need, so that
 * two of them never read the same; elsewhere the settings decide. Only the figures drawn have a
 * currency: a year or a number of customers along X is written as it is.
 */

import type { ChartSpec, DatePart, Dimension, TextPlace, ValueFormat } from 'abscisse'

import { i18n } from '@/i18n'

import { type ChartValues, valueNamed } from './settings/values'

const t = i18n.global.t

/**
 * Places where each choice shortens the large numbers.
 */
const SHORTENED: Record<string, readonly TextPlace[]> = {
  never: [],
  axes: ['axis'],
  labels: ['axis', 'label'],
  everywhere: ['axis', 'label', 'tooltip'],
}

/**
 * Numbers from which a number is shortened.
 */
const LARGE = 1000

/**
 * Writes the values of a chart.
 *
 * @param spec What the chart draws: it tells the figures, the dates and the parts of dates.
 * @param values Values of the settings.
 * @param currency Currency of the figures, `EUR`; `null` for none.
 */
export function chartFormat(
  spec: ChartSpec,
  values: ChartValues,
  currency: string | null = null,
): ValueFormat {
  const language = i18n.global.locale.value
  const shortened = SHORTENED[String(valueNamed('compact', values))] ?? []
  const digits = String(valueNamed('digits', values))
  const unit: Intl.NumberFormatOptions =
    currency === null ? {} : { style: 'currency', currency, currencyDisplay: 'narrowSymbol' }

  const share = new Intl.NumberFormat(language, {
    style: 'percent',
    maximumFractionDigits: Number(valueNamed('share.digits', values)),
  })
  // Fifteen digits: all those a number holds, without the noise of its last ones (0.1 + 0.2).
  const exact = { maximumSignificantDigits: 15 }
  const whole = new Intl.NumberFormat(language, { ...unit, ...exact })
  const fixed =
    digits === 'auto'
      ? whole
      : new Intl.NumberFormat(language, {
          ...unit,
          minimumFractionDigits: Number(digits),
          maximumFractionDigits: Number(digits),
        })
  const short = new Intl.NumberFormat(language, {
    ...unit,
    notation: 'compact',
    minimumFractionDigits: 0,
    maximumFractionDigits: Number(valueNamed('compact.digits', values)),
  })
  const shortTick = new Intl.NumberFormat(language, { ...unit, ...exact, notation: 'compact' })
  const plain = new Intl.NumberFormat(language, { ...exact, useGrouping: false })

  // In a histogram, X is the figure, and Y counts the rows.
  const histogram = spec.kind === 'histogram'
  const figures = new Set(histogram ? [spec.x?.field] : spec.y.map(({ field }) => field))
  const counts = new Intl.NumberFormat(language)
  const dimensions = new Map(
    // The years of X as series keep to X what tells its part of a date.
    [spec.series, ...(spec.levels ?? []), spec.x]
      .filter((dimension) => dimension !== undefined)
      .map((dimension) => [dimension.field, dimension]),
  )

  // A number of rows, or of values, is no amount.
  const counted = new Set(
    spec.y.filter(({ compute }) => compute === 'count').map(({ field }) => field),
  )
  const plainly =
    currency !== null && counted.size > 0 && !histogram ? chartFormat(spec, values) : null

  return (value, field, place) => {
    // Beside a calendar.
    if (place === 'day-of-week') return writePart(Number(value), 'day-of-week', language)
    if (plainly !== null && counted.has(field)) return plainly(value, field, place)
    if (typeof value === 'string') {
      return isDate(dimensions.get(field)) ? writeDate(value, place, language) : value
    }
    if (place === 'share') return share.format(value / 100)
    if (!figures.has(field)) {
      const part = dimensions.get(field)?.part
      if (part !== undefined) return writePart(value, part, language)
      return dimensions.has(field) ? plain.format(value) : counts.format(value)
    }
    if (shortened.includes(place) && Math.abs(value) >= LARGE) {
      return (place === 'axis' ? shortTick : short).format(value)
    }
    return (place === 'axis' ? whole : fixed).format(value)
  }
}

/**
 * Reads a number typed, with a point or a comma; `null` when it is none.
 *
 * @param text Text typed.
 */
export function readNumber(text: string): number | null {
  const plain = text.replace(/\s/g, '').replace(',', '.')
  const number = Number(plain)
  return plain === '' || !Number.isFinite(number) ? null : number
}

/**
 * Does a column give dates?
 *
 * @param dimension Column that groups the rows, if the field is one.
 */
function isDate(dimension: Dimension | undefined): boolean {
  return dimension !== undefined && (dimension.period !== undefined || dimension.type === 'date')
}

/**
 * Forms of a year, of a month and of a day, by the length of their name; on an axis, the longer
 * period is written under it.
 */
const FORMS: Record<
  number,
  { tick: Intl.DateTimeFormatOptions; full: Intl.DateTimeFormatOptions }
> = {
  7: { tick: { month: 'short' }, full: { month: 'long', year: 'numeric' } },
  10: { tick: { day: 'numeric' }, full: { day: 'numeric', month: 'long', year: 'numeric' } },
}

/**
 * Writes a date from its neutral name: `2026-Q1`, `2026-01`, `2026-01-04T10`.
 *
 * @param name Name of the date.
 * @param place Where it is written.
 * @param language Language shown.
 */
function writeDate(name: string, place: TextPlace, language: string): string {
  const [, year = '', letter, number = ''] = /^(\d{4})-([HQW])(\d+)$/.exec(name) ?? []
  if (letter !== undefined) {
    const short = writeNumbered(letter, Number(number))
    return place === 'tick' ? short : `${short} ${year}`
  }
  const [day = '', time] = name.split('T')
  const clock = time === undefined ? '' : time.length === 2 ? `${time}:00` : time
  if (clock !== '' && place === 'tick') return clock
  const form = FORMS[day.length]
  if (form === undefined || !/^\d{4}-\d\d(-\d\d)?$/.test(day)) return name
  const date = new Date(`${day.padEnd(10, '-01')}T00:00Z`)
  const written = new Intl.DateTimeFormat(language, {
    ...(place === 'tick' ? form.tick : form.full),
    timeZone: 'UTC',
  }).format(date)
  return clock === '' ? written : `${written} ${clock}`
}

/**
 * Writes a period told by its number in the year.
 *
 * @param letter `H`, a half-year; `Q`, a quarter; `W`, a week.
 * @param number Its number.
 */
function writeNumbered(letter: string, number: number): string {
  if (letter === 'H') return t('chart.number.half_year', { half: number })
  return letter === 'Q'
    ? t('chart.number.quarter', { quarter: number })
    : t('chart.number.week', { week: number })
}

/**
 * Writes a part of a date, all years together.
 *
 * @param value Value of the part, 1 for January or for Monday.
 * @param part Part of the date.
 * @param language Language shown.
 */
function writePart(value: number, part: DatePart, language: string): string {
  // 2024 starts on a Monday: its first days name those of the week.
  const name = (month: number, day: number, form: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(language, { ...form, timeZone: 'UTC' }).format(
      Date.UTC(2024, month, day),
    )
  switch (part) {
    case 'month':
      return name(value - 1, 1, { month: 'short' })
    case 'day-of-week':
      return name(0, value, { weekday: 'short' })
    case 'quarter':
      return writeNumbered('Q', value)
    case 'week':
      return writeNumbered('W', value)
    case 'hour':
      return `${String(value).padStart(2, '0')}:00`
    default:
      return String(value)
  }
}
