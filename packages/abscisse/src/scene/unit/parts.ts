/**
 * What the marks count: the drawings, one per value of X when there are series, their parts, and
 * the number of marks of each one.
 */

import { given } from '../../settings/words'
import type { Value } from '../../contracts/data'
import { ChartError } from '../../messages'
import { MAX_MARKS } from '../../settings/schema'
import { textOfX } from '../kinds'
import { colorOf, type Entry } from '../legend'
import type { Model } from '../model'
import { nameOfValue, paint } from '../paint'
import type { Setting } from '../setting'

/**
 * A part of a drawing.
 */
export interface UnitPart {
  name: string
  color: string
  value: number
  marks: number

  /**
   * What a click on it tells.
   */
  picked: { x: Value; series?: string }

  /**
   * Whether it is what is left of the whole, which no row gives.
   */
  rest: boolean
}

/**
 * A drawing: its parts, in their order.
 */
export interface Tile {
  title: string
  sum: number
  parts: UnitPart[]
}

/**
 * The drawings, and the value of one mark, `null` when the marks count shares.
 */
export interface Units {
  tiles: Tile[]
  each: number | null

  /**
   * Parts left out for want of a value.
   */
  without: number
}

/**
 * Names of the parts, with their colors.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
export function entriesOfUnits(model: Model, setting: Setting): Entry[] {
  const { spec, options, format } = setting
  if (spec.series !== undefined) {
    return model.series.map(({ name }, index) => ({ name, color: colorOf(model, index, setting) }))
  }
  const { field = '' } = spec.x ?? {}
  return model.x.map((value, place) => ({
    name: textOfX(model, place, (one) => format(one, field, 'label')),
    color: paint(options, place, nameOfValue(value)),
  }))
}

/**
 * Counts the marks.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 * @throws ChartError On a negative figure, parts greater than their whole, or too many marks.
 */
export function unitsOf(model: Model, setting: Setting): Units {
  const { spec, options, format, describe, theme } = setting
  const { unit } = options
  const entries = entriesOfUnits(model, setting)
  const alone = spec.series === undefined
  const { field = '' } = spec.x ?? {}
  let without = 0
  const tiles = (alone ? [0] : [...model.x.keys()]).map((place): Tile => {
    const parts = entries.flatMap(({ name, color }, index): UnitPart[] => {
      const [own, at] = alone ? [model.series[0], index] : [model.series[index], place]
      const value = own?.values[at] ?? null
      if (value === null) {
        if (own?.empty[at] !== true) without += alone ? 1 : 0
        return []
      }
      if (value < 0) throw new ChartError('unit-negative', { name })
      const x = model.x[at] ?? null
      const picked = alone ? { x } : { x, series: name }
      return [{ name, color, value, marks: 0, picked, rest: false }]
    })
    const sum = Number(parts.reduce((all, { value }) => all + value, 0).toPrecision(15))
    const title = alone
      ? ''
      : spec.x === undefined
        ? ''
        : textOfX(model, place, (value) => format(value, field, 'label'))
    return { title, sum, parts }
  })
  const whole = given(unit.whole)
  for (const tile of tiles) {
    if (whole !== null && tile.sum > whole * (1 + 1e-9)) {
      throw new ChartError('unit-whole', { sum: tile.sum, whole })
    }
    if (whole === null || tile.sum >= whole) continue
    const name = describe({ code: 'unit-rest', values: {} })
    const value = Number((whole - tile.sum).toPrecision(15))
    const picked = { x: null }
    tile.parts.push({ name, color: theme.axis, value, marks: 0, picked, rest: true })
    tile.sum = whole
  }
  if (unit.by === 'share') {
    for (const tile of tiles) {
      share(tile, tile.sum > 0 ? unit.marks : 0)
    }
    checkMany(tiles)
    return { tiles, each: null, without }
  }
  const greatest = tiles.reduce((all, { sum }) => all + sum, 0)
  const each = given(unit.perMark) ?? valueOfMark(tiles, greatest, unit.maxMarks)
  for (const tile of tiles) share(tile, Math.round(tile.sum / each))
  checkMany(tiles)
  return { tiles, each, without }
}

/**
 * Refuses more marks than a page can show.
 *
 * @param tiles Drawings.
 * @throws ChartError When there are too many.
 */
function checkMany(tiles: readonly Tile[]): void {
  const count = tiles.flatMap(({ parts }) => parts).reduce((all, { marks }) => all + marks, 0)
  if (count > MAX_MARKS) throw new ChartError('unit-too-many', { count, most: MAX_MARKS })
}

/**
 * Value of one mark: 1 for whole numbers that are few, else a round number, 1, 2 or 5 followed by
 * zeros, that keeps the marks under a number.
 *
 * @param tiles Drawings.
 * @param sum Sum of all their figures.
 * @param most Most marks.
 */
function valueOfMark(tiles: readonly Tile[], sum: number, most: number): number {
  const integers = tiles.every(({ parts }) => parts.every(({ value }) => Number.isInteger(value)))
  if (sum === 0 || (integers && sum <= most)) return 1
  const rough = sum / most
  const power = 10 ** Math.floor(Math.log10(rough))
  const step = [1, 2, 5, 10].find((one) => one * power >= rough * (1 - 1e-9)) ?? 10
  return Number((step * power).toPrecision(12))
}

/**
 * Shares marks between the parts, by their greatest remainders: the total is exact. A part with a
 * value has one mark at least, taken from the largest ones.
 *
 * @param tile Drawing.
 * @param total Marks to share.
 */
function share({ parts, sum }: Tile, total: number): void {
  if (sum === 0) return
  const exact = parts.map(({ value }) => (value * total) / sum)
  parts.forEach((part, index) => (part.marks = Math.floor((exact[index] as number) + 1e-9)))
  let left = total - parts.reduce((all, { marks }) => all + marks, 0)
  const remainder = (index: number) => (exact[index] as number) - (parts[index] as UnitPart).marks
  for (const index of [...parts.keys()].toSorted((a, b) => remainder(b) - remainder(a))) {
    if (left <= 0) break
    ;(parts[index] as UnitPart).marks += 1
    left -= 1
  }
  for (const part of parts) {
    if (part.marks > 0 || part.value === 0) continue
    const largest = parts.reduce((a, b) => (b.marks > a.marks ? b : a))
    // Fewer marks than parts: the drawing says less than its legend, and the tooltip says all.
    if (largest.marks <= 1) continue
    largest.marks -= 1
    part.marks = 1
  }
}
