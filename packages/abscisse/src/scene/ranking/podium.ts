/**
 * Ranking without periods: three steps, the first one in the middle, then the rest below on lines.
 * The height of a step says the rank, never the value, which is written: no bar misleads. In a
 * narrow frame, the steps become three lines put forward.
 */

import { limitOf } from '../../settings/words'
import { textColorOn } from '../ink'
import { colorOf } from '../legend'
import type { Box } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from '../shapes'
import { cut } from '../texts'
import { isShown, type RankingModel } from './standings'

/**
 * Width under which the steps become lines.
 */
const NARROW = 400

/**
 * Width from which the rest stands on two columns, and room between them.
 */
const TWO = 560
const BETWEEN = 32

/**
 * Height of a line of the rest.
 */
const LINE = 24

/**
 * Room above the steps, for a name and a value.
 */
const OVER = 34

/**
 * Height of the steps by rank, as a share of the first one.
 */
const STEPS = [1, 0.7, 0.46]

/**
 * Order of the steps, from the left.
 */
const ORDER = [1, 0, 2]

/**
 * Width of a bold text compared with the same one in regular letters.
 */
const BOLD = 1.12

/**
 * A series of the podium.
 */
export interface Standing {
  /**
   * Its place in the figures.
   */
  series: number
  rank: number
  name: string
  color: string
  value: number

  /**
   * What is written: its value, and its gap with the first when it is asked.
   */
  text: string

  /**
   * Its gap with the first, `''` for the first ones.
   */
  gap: string
}

/**
 * A series drawn, and its room, where the pointer finds it.
 */
export interface PlacedStanding extends Standing {
  box: Box
}

/**
 * Draws a podium.
 *
 * @param model Figures.
 * @param room Room of the drawing.
 * @param setting Settings and texts.
 */
export function drawPodium(
  model: RankingModel,
  room: Box,
  setting: Setting,
): Pick<Scene, 'shapes' | 'podium'> {
  const list = standingsOf(model, setting)
  const [first, rest] = [list.slice(0, 3), list.slice(3)]
  const width = room.right - room.left
  const height = room.bottom - room.top
  const narrow = width < NARROW
  const placed: PlacedStanding[] = []
  if (narrow) {
    const lines = drawForward(first, room, placed, setting)
    const top = Math.min(room.bottom, lines.bottom + 6)
    const others = drawRest(rest, { ...room, top }, 1, placed, setting)
    return { shapes: [...lines.shapes, ...others], podium: placed }
  }
  const columns = width >= TWO && rest.length > 3 ? 2 : 1
  const wanted = rest.length === 0 ? 0 : Math.ceil(rest.length / columns) * LINE + 12
  const below = Math.min(wanted, Math.max(0, Math.min(height * 0.45, height - OVER - 80)))
  // Not even one line: the steps alone, the rest being counted.
  const floor = room.bottom - (below < LINE + 12 ? (rest.length === 0 ? 2 : LINE) : below)
  const steps = drawSteps(first, { ...room, bottom: floor }, placed, setting)
  const others = drawRest(rest, { ...room, top: floor + 12 }, columns, placed, setting)
  return { shapes: [...steps, ...others], podium: placed }
}

/**
 * The series ranked, the first ones first.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
function standingsOf({ figures, ranks, rows }: RankingModel, setting: Setting): Standing[] {
  const { options, format } = setting
  const { maxRanks, difference: asked } = options.ranking
  const order = [...figures.series.keys()]
    .filter((index) => isShown(ranks[index]?.[0], limitOf(maxRanks)))
    .toSorted((a, b) => (rows[a]?.[0] ?? 0) - (rows[b]?.[0] ?? 0))
  const best = figures.series[order[0] ?? 0]?.values[0] ?? 0
  return order.map((series) => {
    const { label = '', field = '', values = [] } = figures.series[series] ?? {}
    const value = values[0] ?? 0
    // The difference of two decimals ends with a digit too many.
    const away = Number((value - best).toPrecision(12))
    const gap = away === 0 ? '' : `${away > 0 ? '+' : '−'}${format(Math.abs(away), field, 'label')}`
    const own = format(value, field, 'label')
    return {
      series,
      rank: ranks[series]?.[0] ?? 0,
      name: label,
      color: colorOf(figures, series, setting),
      value,
      text: asked && gap !== '' ? `${own} (${gap})` : own,
      gap,
    }
  })
}

/**
 * Draws the three steps on their floor.
 *
 * @param first The three first ones, at most.
 * @param room Room of the steps.
 * @param placed Receives what is drawn.
 * @param setting Settings and texts.
 */
function drawSteps(
  first: readonly Standing[],
  room: Box,
  placed: PlacedStanding[],
  setting: Setting,
): Shape[] {
  const { theme, measure } = setting
  const { top, bottom: floor } = room
  const width = room.right - room.left
  const highest = Math.max(1, floor - top - OVER)
  const span = Math.min(width - 16, (floor - top) * 2.3, 620)
  const slot = span / 3
  const start = room.left + (width - span) / 2
  const shapes = ORDER.flatMap((place, column): Shape[] => {
    const left = start + column * slot + 3
    const wide = slot - 6
    const one = first[place]
    if (one === undefined) {
      const y = floor - highest * (STEPS[place] ?? 0)
      const d = `M${left},${floor}V${y}h${wide}V${floor}`
      const line = { fill: 'none', stroke: theme.axis, 'stroke-dasharray': '4 4' }
      return [{ name: 'path', attributes: { d, ...line } }]
    }
    const height = highest * (STEPS[Math.min(3, one.rank) - 1] ?? 0)
    const y = floor - height
    const middle = left + wide / 2
    placed.push({ ...one, box: { left, right: left + wide, top: y - OVER, bottom: floor } })
    const corner = Math.min(4, height)
    const face = `M${left},${floor}V${y + corner}q0,${-corner} ${corner},${-corner}h${wide - 2 * corner}q${corner},0 ${corner},${corner}V${floor}Z`
    const figure = Math.min(height * 0.5, slot * 0.45, 84)
    const rank = textAt(
      middle,
      y + height / 2 + figure * 0.36,
      String(one.rank),
      inkFor(one.color, setting),
      'middle',
    )
    return [
      { name: 'path', attributes: { d: face, fill: one.color } },
      { ...rank, attributes: { ...rank.attributes, 'font-size': figure, 'font-weight': 700 } },
      bold(textAt(middle, y - 20, cut(one.name, slot / BOLD - 4, measure), theme.text, 'middle')),
      textAt(middle, y - 6, fitting(one, slot - 4, setting), theme.muted, 'middle'),
    ]
  })
  const line = { x1: start - 10, x2: start + span + 10, y1: floor, y2: floor, stroke: theme.axis }
  return [...shapes, { name: 'line', attributes: line }]
}

/**
 * Draws the three first ones as lines put forward, for a narrow frame.
 *
 * @param first The three first ones, at most.
 * @param room Room of the drawing.
 * @param placed Receives what is drawn.
 * @param setting Settings and texts.
 */
function drawForward(
  first: readonly Standing[],
  room: Box,
  placed: PlacedStanding[],
  setting: Setting,
): { shapes: Shape[]; bottom: number } {
  const { measure } = setting
  const { left, right } = room
  let top = room.top + 2
  const shapes = first.flatMap((one): Shape[] => {
    const height = 38 - 5 * (Math.min(3, one.rank) - 1)
    const middle = top + height / 2 + FONT_SIZE / 3
    const ink = inkFor(one.color, setting)
    const box = { left, right, top, bottom: top + height }
    placed.push({ ...one, box })
    top += height + 3
    const value = fitting(one, (right - left) / 2, setting)
    const room = right - left - 56 - measure(value)
    return [
      {
        name: 'rect',
        attributes: { x: left, y: box.top, width: right - left, height, rx: 4, fill: one.color },
      },
      bold(textAt(left + 16, middle, String(one.rank), ink, 'middle')),
      bold(textAt(left + 36, middle, cut(one.name, room / BOLD, measure), ink)),
      textAt(right - 10, middle, value, ink, 'end'),
    ]
  })
  return { shapes, bottom: top }
}

/**
 * Draws those who follow, one line each, in columns; those without room are counted.
 *
 * @param rest Those who follow.
 * @param room Room below the steps.
 * @param columns Number of columns.
 * @param placed Receives what is drawn.
 * @param setting Settings and texts.
 */
function drawRest(
  rest: readonly Standing[],
  room: Box,
  columns: number,
  placed: PlacedStanding[],
  setting: Setting,
): Shape[] {
  const { theme, measure, describe } = setting
  if (rest.length === 0) return []
  const width = (room.right - room.left - (columns - 1) * BETWEEN) / columns
  const fitted = Math.max(0, Math.floor((room.bottom - room.top) / LINE))
  const all = Math.ceil(rest.length / columns)
  const lines = all > fitted ? Math.max(0, fitted - 1) : all
  const kept = rest.slice(0, lines * columns)
  const numbers = Math.max(...kept.map(({ rank }) => measure(String(rank))), 14)
  const shapes = kept.flatMap((one, index): Shape[] => {
    const line = index % lines
    const left = room.left + Math.floor(index / lines) * (width + BETWEEN)
    const [right, top] = [left + width, room.top + line * LINE]
    placed.push({ ...one, box: { left, right, top, bottom: top + LINE } })
    const y = top + 16
    const value = fitting(one, width * 0.6, setting)
    const start = left + numbers + 12
    const name = cut(one.name, right - start - 12 - measure(value), measure)
    const parting = { x1: left, x2: right, y1: top, y2: top, stroke: theme.axis }
    return [
      ...(line === 0 ? [] : [{ name: 'line' as const, attributes: parting }]),
      textAt(left + numbers, y, String(one.rank), theme.muted, 'end'),
      textAt(start, y, name, theme.text),
      textAt(right, y, value, theme.text, 'end'),
    ]
  })
  const left = rest.length - kept.length
  if (left === 0) return shapes
  const text = describe({ code: 'ranking-more', values: { count: left } })
  const y = Math.min(room.bottom - 6, room.top + lines * LINE + 16)
  return [...shapes, textAt((room.left + room.right) / 2, y, text, theme.muted, 'middle')]
}

/**
 * The value of a series, without its gap when it has no room.
 *
 * @param one Series.
 * @param room Room of the text.
 * @param setting Texts.
 */
function fitting({ text, gap }: Standing, room: number, { measure }: Setting): string {
  if (measure(text) <= room) return text
  return cut(gap === '' ? text : text.replace(` (${gap})`, ''), room, measure)
}

/**
 * Writes a text in bold.
 *
 * @param shape Text.
 */
function bold(shape: Shape): Shape {
  return { ...shape, attributes: { ...shape.attributes, 'font-weight': 600 } }
}

/**
 * Color of a text over a color.
 *
 * @param color Color behind it.
 * @param setting Colors.
 */
function inkFor(color: string, { ink, theme }: Setting): string {
  return ink?.(color) ?? textColorOn(color) ?? theme.surface
}
