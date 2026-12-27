/**
 * The axis of X: what is written under the figures, and the height it takes. Dates go on two rows,
 * numbers on round values, texts under their point, each kept within the drawing.
 */

import type { Dimension } from '../contracts/spec'
import type { ValueFormat } from '../contracts/chart'
import type { Frame, NumberScale } from './axes'
import { MIN_GAP, type DateTier, tierFits, placeDates } from './dateAxis'
import { textOfX, writerOf } from './kinds'
import type { TextMeasure } from './measure'
import type { Model } from './model'
import { FONT_SIZE, type Shape, textAt, type Theme } from './shapes'
import type { CompleteOptions } from '../settings/schema'
import { cut, wrap } from './texts'

/**
 * Height of a line of text.
 */
export const LINE_HEIGHT = Math.round(FONT_SIZE * 1.4)

/**
 * Room between the figures and the texts under them.
 */
const GAP = 6

/**
 * Narrowest room where a text cut still says something.
 */
export const READABLE = 44

/**
 * Share of the length of a text turned by 45 degrees that it takes in width and in height.
 */
const TURN = Math.SQRT1_2

/**
 * What the axis is made from.
 */
export interface XAxisInput {
  model: Model
  settings: CompleteOptions['axes']['x']
  dimension: Dimension | undefined

  /**
   * Whether the numbers are names, each one written as it is: parts of dates, or those of bars.
   */
  parts: boolean
  format: ValueFormat
  measure: TextMeasure
  theme: Theme

  /**
   * First and last positions of the figures.
   */
  range: readonly [number, number]
  width: number

  /**
   * Position of a place, for numbers and dates.
   */
  scale: NumberScale

  /**
   * Position of each value of X.
   */
  positions: readonly number[]

  /**
   * Room of each value of X.
   */
  slot: number
}

/**
 * An axis ready to be drawn, once the figures have their height.
 */
export interface XAxis {
  height: number
  draw(frame: Frame): Shape[]
}

/**
 * A text of the axis.
 */
interface Tick {
  x: number
  lines: string[]
}

/**
 * Prepares the axis of X.
 *
 * @param input Figures, settings and room.
 */
export function prepareXAxis(input: XAxisInput): XAxis {
  const { settings, measure, theme, width, range } = input
  const turned = settings.labels.overflow === 'rotate'
  const { ticks, tiers, turn } = turned ? turnedTicks(input) : { ...plainTicks(input), turn: false }
  const longest = Math.max(0, ...ticks.map(({ lines }) => measure(lines[0] ?? '')))
  const rows = Math.max(1, ...ticks.map(({ lines }) => lines.length))
  const texts = turn ? Math.ceil(longest * TURN) + FONT_SIZE : rows * LINE_HEIGHT
  const title = settings.title === '' ? 0 : LINE_HEIGHT + 2
  const height = GAP + texts + (tiers.length > 0 ? LINE_HEIGHT + 2 : 0) + title

  return {
    height,
    draw(frame) {
      const top = frame.bottom + GAP
      const base = top + FONT_SIZE
      const lines = settings.grid ? ticks.map(({ x }) => gridLine(x, frame, theme)) : []
      const labels = ticks.flatMap(({ x, lines: own }) =>
        turn
          ? [turnedText(own[0] ?? '', x, base, theme)]
          : own.map((text, row) =>
              textAt(
                within(x, text, width, measure),
                base + row * LINE_HEIGHT,
                text,
                theme.muted,
                'middle',
              ),
            ),
      )
      const under = top + texts
      const years = tiers.flatMap((tier) => drawTier(tier, under, range[0], input))
      const middle = (frame.left + frame.right) / 2
      const foot = under + (tiers.length > 0 ? LINE_HEIGHT + 2 : 0) + FONT_SIZE + 2
      const name = cut(settings.title, width, measure)
      const last = title === 0 ? [] : [textAt(middle, foot, name, theme.text, 'middle')]
      return [...lines, ...labels, ...years, ...last]
    },
  }
}

/**
 * Position of the middle of a text, kept within the drawing.
 *
 * @param x Position wanted.
 * @param text Text.
 * @param width Width of the drawing.
 * @param measure Measures a text.
 */
function within(x: number, text: string, width: number, measure: TextMeasure): number {
  const half = measure(text) / 2
  return Math.max(half, Math.min(width - half, x))
}

/**
 * A line of the grid.
 *
 * @param x Its position.
 * @param frame Room of the figures.
 * @param theme Colors.
 */
function gridLine(x: number, frame: Frame, theme: Theme): Shape {
  const { top, bottom } = frame
  return { name: 'line', attributes: { x1: x, x2: x, y1: top, y2: bottom, stroke: theme.axis } }
}

/**
 * A text turned by 45 degrees, whose end is under its point.
 *
 * @param text Text.
 * @param x Position of its point.
 * @param y Position of its base line.
 * @param theme Colors.
 */
function turnedText(text: string, x: number, y: number, theme: Theme): Shape {
  const shape = textAt(0, 0, text, theme.muted, 'end')
  const transform = `translate(${Math.round(x + 4)} ${Math.round(y)}) rotate(-45)`
  return { ...shape, attributes: { ...shape.attributes, transform } }
}

/**
 * A longer period and the line that parts it from the one before.
 *
 * @param tier Longer period.
 * @param top Top of its row.
 * @param start First position of the figures.
 * @param input Room and colors.
 */
function drawTier(tier: DateTier, top: number, start: number, input: XAxisInput): Shape[] {
  const { theme, measure, width } = input
  const { from, to, text } = tier
  const line: Shape = {
    name: 'line',
    attributes: { x1: from, x2: from, y1: top, y2: top + LINE_HEIGHT, stroke: theme.axis },
  }
  const alone = from === start && to === input.range[1]
  const x = within((from + to) / 2, text, width, measure)
  const label = textAt(x, top + FONT_SIZE + 1, text, theme.text, 'middle')
  return [...(from > start ? [line] : []), ...(alone || tierFits(tier, measure) ? [label] : [])]
}

/**
 * Texts of the axis side by side, by the type of X.
 *
 * @param input Figures, settings and room.
 */
function plainTicks(input: XAxisInput): { ticks: Tick[]; tiers: DateTier[] } {
  const { model, measure, parts, dimension, format, slot } = input
  const { placing } = model
  if (placing.kind === 'dates') return dateTicks(input, measure)
  if (placing.kind === 'bins' || (placing.kind === 'numbers' && !parts))
    return { ticks: numberTicks(input), tiers: [] }
  const written = writerOf(format, dimension, 'axis')
  const write = (place: number) => textOfX(model, place, written)
  const mode = placing.kind === 'numbers' ? 'thin' : modeOf(input, slot)
  if (mode === 'thin') return { ticks: thin(input, measure), tiers: [] }
  const room = Math.max(0, slot - 6)
  const lines = (place: number) =>
    mode === 'wrap' ? wrap(write(place), room, measure) : [cut(write(place), room, measure)]
  return {
    ticks: model.x.map((_, place) => ({
      x: input.positions[place] as number,
      lines: lines(place),
    })),
    tiers: [],
  }
}

/**
 * What to do of texts that may not fit: a text cut to a letter or two says nothing, whatever the
 * setting, and one in two is written instead.
 *
 * @param input Figures and settings.
 * @param slot Room of each text.
 */
function modeOf(input: XAxisInput, slot: number): 'thin' | 'wrap' | 'truncate' {
  const { overflow } = input.settings.labels
  if (overflow === 'thin' || slot < READABLE) return 'thin'
  return overflow === 'wrap' ? 'wrap' : 'truncate'
}

/**
 * Texts of the axis turned, when they do not fit side by side.
 *
 * @param input Figures, settings and room.
 */
function turnedTicks(input: XAxisInput): { ticks: Tick[]; tiers: DateTier[]; turn: boolean } {
  const { model, measure } = input
  const { labels } = input.settings
  const plain = plainTicks({
    ...input,
    settings: { ...input.settings, labels: { ...labels, overflow: 'thin' } },
  })
  const all = plain.ticks.length === model.x.length
  const { kind } = model.placing
  if (all || kind === 'bins' || (kind === 'numbers' && !input.parts))
    return { ...plain, turn: false }
  // Turned, a text only takes its height along the axis.
  const room = () => FONT_SIZE
  const { ticks, tiers } =
    model.placing.kind === 'dates'
      ? dateTicks(input, room)
      : { ticks: thin(input, room), tiers: [] }
  const shorten = ({ x, lines }: Tick): Tick => {
    // A text goes down to the left of its point: it must not leave the drawing.
    const most = Math.min(labels.maxLength, (x + 4) / TURN)
    return { x, lines: [cut(lines[0] ?? '', most, measure)] }
  }
  return { ticks: ticks.map(shorten), tiers, turn: true }
}

/**
 * Dates on their two rows.
 *
 * @param input Figures and room.
 * @param room Room that a date takes along the axis.
 */
function dateTicks(input: XAxisInput, room: TextMeasure): { ticks: Tick[]; tiers: DateTier[] } {
  const { model, measure, dimension, format, range, scale } = input
  if (model.placing.kind !== 'dates') return { ticks: [], tiers: [] }
  const { ticks, tiers } = placeDates({
    placing: model.placing,
    names: model.x.map(String),
    at: scale.at,
    range,
    room,
    measure,
    field: dimension?.field ?? '',
    format,
  })
  return { ticks: ticks.map(({ x, text }) => ({ x, lines: [text] })), tiers }
}

/**
 * Round numbers, as many as fit.
 *
 * @param input Figures and room.
 */
function numberTicks({ scale, format, dimension, measure, range }: XAxisInput): Tick[] {
  const write = writerOf(format, dimension, 'axis')
  const ticksOf = (count: number) =>
    scale.ticks(count).map((value) => ({ x: scale.at(value), lines: [write(value)] }))
  for (const count of [10, 8, 6, 5, 4, 3, 2]) {
    const ticks = ticksOf(count)
    const widest = Math.max(0, ...ticks.map(({ lines }) => measure(lines[0] ?? '')))
    if ((widest + MIN_GAP) * (ticks.length - 1) <= range[1] - range[0]) return ticks
  }
  return ticksOf(1).slice(0, 1)
}

/**
 * Texts of the points, all of them, or one in two and so on.
 *
 * @param input Figures and room.
 * @param room Room that a text takes along the axis.
 */
function thin(input: XAxisInput, room: TextMeasure): Tick[] {
  const { model, positions, dimension, format } = input
  const write = writerOf(format, dimension, 'axis')
  const count = model.x.length
  const slot = Math.max(input.slot, 1e-6)
  // The texts that could never fit are not even written: there may be a million of them.
  let every = Math.max(1, Math.ceil(MIN_GAP / slot))
  for (;;) {
    const ticks: Tick[] = []
    let widest = 0
    for (let place = 0; place < count; place += every) {
      const text = textOfX(model, place, write)
      widest = Math.max(widest, room(text))
      ticks.push({ x: positions[place] as number, lines: [text] })
    }
    if (ticks.length < 2 || widest + MIN_GAP <= every * slot) return ticks
    every = Math.max(every + 1, Math.ceil((widest + MIN_GAP) / slot))
  }
}
