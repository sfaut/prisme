/**
 * Fixed lines: a target, a threshold, a date. The axis of the figures makes room for them, unless
 * its bounds are given; a line that has no place is told in words.
 */

import { given } from '../settings/words'
import type { Reference } from '../contracts/options'
import type { Value } from '../contracts/data'
import { finer, readName } from '../dates/names'
import { dateOf } from '../dates/instant'
import { PERIODS } from '../dates/intervals'
import { refused } from '../settings/rules'
import type { Along } from './along'
import type { Frame } from './axes'
import type { Model } from './model'
import { placeOf } from './places'
import type { Box, Room } from './room'
import type { Setting } from './setting'
import { hasBars } from './kinds'
import { FONT_SIZE, type Shape, textAt, withHalo } from './shapes'

/**
 * A fixed line that has its place.
 */
export interface Fixed {
  reference: Reference

  /**
   * Its position on X, or its value on the axis of the figures.
   */
  at: number
}

/**
 * Values of the lines drawn across the axis of the figures.
 *
 * @param setting Settings.
 * @throws ChartError On a line whose value is not a number.
 */
export function valuesOfReferences({ options }: Pick<Setting, 'options'>): number[] {
  return options.references.flatMap(({ axis, at }, index) => {
    if (axis !== 'y') return []
    if (typeof at === 'number') return [at]
    throw refused(`options.references[${index}].at`, at, 'a number, for the axis "y"')
  })
}

/**
 * Finds the place of the fixed lines, and the names of those that have none.
 *
 * @param model Figures.
 * @param along Places along X.
 * @param range First and last positions of X.
 * @param setting Settings.
 */
export function placeReferences(
  model: Model,
  along: Along,
  range: readonly [number, number],
  setting: Setting,
): { placed: Fixed[]; outside: string[] } {
  const { spec, options } = setting
  const { scale } = options.axes.y
  const [min, max] = [given(options.axes.y.min), given(options.axes.y.max)]
  const [low, high] = spec.stack === 'share' ? [min ?? 0, max ?? 100] : [min, max]
  valuesOfReferences(setting)
  const placed: Fixed[] = []
  const outside: string[] = []
  options.references.forEach((reference, index) => {
    const { axis, at, label } = reference
    let where: number | null
    if (axis === 'y') {
      const value = at as number
      const inside = value >= (low ?? -Infinity) && value <= (high ?? Infinity)
      where = inside && (scale !== 'log' || value > 0) ? value : null
    } else {
      const position = positionOf(at, index, model, along, setting)
      const inside = position !== null && position >= range[0] - 0.01 && position <= range[1] + 0.01
      where = inside ? position : null
    }
    if (where === null) outside.push(label === undefined || label === '' ? String(at) : label)
    else placed.push({ reference, at: where })
  })
  return { placed, outside }
}

/**
 * Position of a value of X, `null` when the axis has none for it.
 *
 * @param at Value given.
 * @param index Number of the line, for the errors.
 * @param model Figures.
 * @param along Places along X.
 * @param setting What is drawn.
 */
function positionOf(
  at: Value,
  index: number,
  { x, placing }: Model,
  { positions, scale, slot }: Along,
  { spec }: Setting,
): number | null {
  if (placing.kind === 'bins') return finite(scale.at(Number(at)))
  const known = x.findIndex((value) => value === at || String(value) === String(at))
  if (known >= 0) return positions[known] ?? null
  const bars = hasBars(spec)
  if (placing.kind === 'texts' || x.length < 2 || (placing.kind === 'numbers' && bars)) return null
  if (placing.kind === 'numbers') return finite(scale.at(Number(at)))
  const named = readName(String(at))
  const path = `options.references[${index}].at`
  if (named === null) throw refused(path, at, 'a date, "2026-01-15" for example')
  const { start, unit } = named
  let place = placeOf(start, placing.unit)
  // Months have the same width: a day stands at its share of its month.
  if (PERIODS.indexOf(placing.unit) <= PERIODS.indexOf('month')) {
    place += (dateOf(start.day).date - 1) / 31
  }
  // A bar stands in the middle of its period: a date finer than it is counted from its left side.
  const within = bars && finer(unit, placing.unit) !== placing.unit
  return scale.at(place) - (within ? slot / 2 : 0)
}

/**
 * A position, `null` when the axis has none.
 *
 * @param position Position computed.
 */
function finite(position: number): number | null {
  return Number.isFinite(position) ? position : null
}

/**
 * Draws the fixed lines, and their names where they cover nothing.
 *
 * @param placed Lines, with their place.
 * @param valueAt Position of a value on the axis of the figures.
 * @param frame Room of the figures.
 * @param horizontal Whether the figures go along the width.
 * @param room Room of the texts.
 * @param setting Colors and texts.
 */
export function drawReferences(
  placed: readonly Fixed[],
  valueAt: (value: number) => number,
  frame: Frame,
  horizontal: boolean,
  room: Room,
  { theme, measure }: Setting,
): Shape[] {
  const { left, right, top, bottom } = frame
  const lines: Shape[] = []
  const names: Shape[] = []
  for (const { reference, at } of placed) {
    const { axis, label = '', color = 'auto' } = reference
    const position = axis === 'y' ? valueAt(at) : at
    const upright = (axis === 'x') !== horizontal
    const ends = upright
      ? { x1: position, x2: position, y1: top, y2: bottom }
      : { x1: left, x2: right, y1: position, y2: position }
    const stroke = given(color) ?? theme.text
    const pen = { stroke, 'stroke-width': 1.5, 'stroke-dasharray': '6 4' }
    lines.push({ name: 'line', attributes: { ...ends, ...pen } })
    if (label === '') continue
    const width = measure(label)
    const spots = upright ? besideLine(position, width, frame) : overLine(position, width, frame)
    const boxes = spots.map(({ x, y }) => boxOf(x, y, width))
    let found = room.take(boxes)
    if (found < 0) {
      found = 0
      room.force(boxes[0] as Box)
    }
    const { x, y } = spots[found] as { x: number; y: number }
    names.push(withHalo(textAt(x, y, label, theme.text), theme))
  }
  return [...lines, ...names]
}

/**
 * Box of a text.
 *
 * @param x Its left side.
 * @param y Its base line.
 * @param width Its width.
 */
export function boxOf(x: number, y: number, width: number): Box {
  return { left: x - 2, right: x + width + 2, top: y - FONT_SIZE + 1, bottom: y + 3 }
}

/**
 * Places of a name along an upright line: at its right then at its left, from the top.
 *
 * @param at Position of the line.
 * @param width Width of the name.
 * @param frame Room of the figures.
 */
function besideLine(at: number, width: number, { left, right, top }: Frame) {
  const sides = [at + 5, at - 5 - width].filter((x) => x >= left && x + width <= right)
  const xs = sides.length > 0 ? sides : [Math.max(0, Math.min(right - width, at + 5))]
  return [0, 1, 2, 3].flatMap((row) => xs.map((x) => ({ x, y: top + FONT_SIZE + row * 16 })))
}

/**
 * Places of a name along a flat line: over it then under it, at the right, at the left, then in the
 * middle.
 *
 * @param at Position of the line.
 * @param width Width of the name.
 * @param frame Room of the figures.
 */
function overLine(at: number, width: number, { left, right, top, bottom }: Frame) {
  const xs = [right - width, left + 4, (left + right - width) / 2].map((x) => Math.max(0, x))
  const over = at - 5 - FONT_SIZE >= top - 8 ? [at - 5] : []
  const under = at + 14 <= bottom || over.length === 0 ? [at + 14] : []
  return [...over, ...under].flatMap((y) => xs.map((x) => ({ x, y })))
}
