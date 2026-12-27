/**
 * Layout of the lying bars: the names on the left, one per line, the figures along the bottom. Long
 * names have the room they need, up to a share of the width.
 */

import type { Value } from '../contracts/data'
import { LINE } from './abscissa'
import { placeBars } from './along'
import type { Frame, NumberScale } from './axes'
import { drawBars } from './bars'
import { BETWEEN } from './calendar'
import { drawLabels, roomForLabels } from './labels'
import type { Measure } from './measure'
import type { Model } from './model'
import { tell } from './notes'
import { scaleOrdinate, startOfBars } from './ordinate'
import { plotOf } from './plot'
import { drawReferences, placeReferences } from './references'
import { createRoom } from './room'
import { GAP, type Setting } from './setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from './shapes'
import type { Layer } from './stack'
import { cut, wrap } from './texts'

/**
 * Largest share of the width given to the names.
 */
const NAMES = 0.4

/**
 * Places everything that a chart of lying bars draws.
 *
 * @param model Figures.
 * @param layers Figures placed one over another.
 * @param setting Settings, size and texts.
 */
export function layoutLying(model: Model, layers: readonly Layer[], setting: Setting): Scene {
  const { spec, options, size, theme, measure, format, above = 0 } = setting
  const { width, height } = size
  const { x: axisX, y: axisY } = options.axes
  const { field = '' } = spec.y[0] ?? {}
  const stacked = spec.stack !== undefined
  const place = spec.stack === 'shares' ? 'share' : 'axis'
  const write = (value: number) => format(value, field, place)

  const top = above + (axisX.title === '' ? 4 : LINE + 6)
  const under = GAP + LINE + (axisY.title === '' ? 0 : LINE + 2) + 4
  const about: [number, number] = [top, Math.max(top + 1, height - under)]
  const { outside } = placeReferences(model, placeBars(model, about), about, setting)
  const { partial, notes } = tell(model, layers, placeBars(model, about), about, setting, outside)
  const written = notes.flatMap(({ text, warning }) =>
    wrap(text, width, measure).map((line) => ({ line, warning })),
  )
  const bottom = Math.max(top + 1, height - under - written.length * LINE)
  const along = placeBars(model, [top, bottom])

  const names = namesOf(model, along.positions, along.slot, setting)
  const longest = Math.max(0, ...names.flatMap(({ lines }) => lines.map(measure)))
  const left = Math.min(Math.ceil(longest) + GAP, width / 2)
  const count = Math.max(2, Math.min(8, Math.floor((width - left) / 80)))
  const labels = roomForLabels(model, setting, true)
  const range = (right: number) => {
    const sides = [left + labels.low, Math.max(left + labels.low + 1, right - labels.high)] as const
    return scaleOrdinate(layers, setting, sides, count)
  }
  const ends = range(width).ticks(count).slice(-1).map(write).map(measure)
  const right = Math.max(left + 1, width - Math.ceil((ends[0] ?? 0) / 2) - 2)
  const frame: Frame = { left, right, top, bottom }
  const scale = range(right)
  const bars = drawBars({
    model,
    layers,
    along,
    scale,
    limits: [left, right],
    ends: partial,
    stacked,
    lying: true,
    options,
  })
  const room = createRoom()
  const { placed } = placeReferences(model, along, [top, bottom], setting)
  const fixed = drawReferences(placed, scale.at, frame, true, room, setting)
  const { spots } = bars
  const figures = drawLabels({ model, layers, spots, frame, lying: true, room }, setting)
  const base = bottom + GAP + FONT_SIZE
  const middle = (left + right) / 2
  const title = (text: string, x: number, y: number, anchor: 'start' | 'middle') =>
    text === '' ? [] : [textAt(x, y, cut(text, width, measure), theme.text, anchor)]
  const across = names.map(({ y }): Shape => {
    return { name: 'line', attributes: { x1: left, x2: right, y1: y, y2: y, stroke: theme.line } }
  })
  return {
    width,
    height,
    shapes: [
      ...title(axisX.title, 0, above + FONT_SIZE, 'start'),
      ...drawValues(ticksThatFit(scale, count, write, setting), scale, frame, write, setting),
      ...(axisX.grid ? across : []),
      ...names.flatMap(({ y, lines }) => drawName(lines, y, left - GAP, theme.text)),
      ...title(axisY.title, middle, base + LINE + 2, 'middle'),
      ...bars.shapes,
      ...fixed,
      ...figures,
      ...written.map(({ line, warning }, index) => {
        const y = height - 4 - (written.length - 1 - index) * LINE
        return textAt(0, y, line, warning ? theme.warning : theme.muted)
      }),
    ],
    spots,
    plot: plotOf({ model, layers, frame, along, scale, lying: true, stacked }),
  }
}

/**
 * A name beside its bar.
 */
interface Name {
  y: number
  lines: string[]
}

/**
 * Names of the bars, those that would cover the one above left out. Dates are written whole: there
 * is no second row to tell their year.
 *
 * @param model Figures.
 * @param positions Middle of each bar.
 * @param slot Room of each bar.
 * @param setting Settings and texts.
 */
function namesOf(
  { x, placing }: Model,
  positions: readonly number[],
  slot: number,
  { spec, options, size, format, measure }: Setting,
): Name[] {
  const { overflow } = options.axes.x.labels
  const room = size.width * NAMES
  const rows = overflow === 'wrap' ? Math.max(1, Math.floor((slot - 2) / LINE)) : 1
  const where = placing.kind === 'dates' ? 'label' : 'axis'
  const write = (value: Value) => (value === null ? '—' : format(value, spec.x?.field ?? '', where))
  const names: Name[] = []
  let free = -Infinity
  x.forEach((value, place) => {
    const y = positions[place] as number
    if (y < free) return
    free = y + LINE
    const text = write(value)
    const lines = rows > 1 ? rowsOf(text, room, rows, measure) : [cut(text, room, measure)]
    names.push({ y, lines })
  })
  return names
}

/**
 * Puts a name on several lines, what does not fit cut on the last one.
 *
 * @param text Name.
 * @param room Width of a line.
 * @param rows Most lines.
 * @param measure Measures a text.
 */
function rowsOf(text: string, room: number, rows: number, measure: Measure): string[] {
  const lines = wrap(text, room, measure)
  if (lines.length <= rows) return lines
  const kept = lines.slice(0, rows - 1)
  const said = kept.join(' ').length
  return [...kept, cut(text.slice(said).trimStart(), room, measure)]
}

/**
 * Writes a name, its lines around the middle of its bar.
 *
 * @param lines Its lines.
 * @param y Middle of the bar.
 * @param x End of the text.
 * @param color Color of the text.
 */
function drawName(lines: readonly string[], y: number, x: number, color: string): Shape[] {
  const first = y + FONT_SIZE / 3 - ((lines.length - 1) * LINE) / 2
  return lines.map((line, row) => textAt(x, first + row * LINE, line, color, 'end'))
}

/**
 * Round values along the bottom, as many as fit.
 *
 * @param scale Scale of the figures.
 * @param most Most values.
 * @param write Writes a value.
 * @param setting Measure of the texts.
 */
function ticksThatFit(
  scale: NumberScale,
  most: number,
  write: (value: number) => string,
  { measure }: Setting,
): number[] {
  for (let count = most; count > 1; count -= 1) {
    const ticks = scale.ticks(count)
    const fits = ticks.every((value, index) => {
      const before = ticks[index - 1]
      if (before === undefined) return true
      const room = (measure(write(value)) + measure(write(before))) / 2 + BETWEEN
      return scale.at(value) - scale.at(before) >= room
    })
    if (fits) return ticks
  }
  return scale.ticks(1).slice(0, 1)
}

/**
 * Lines and values of the axis of the figures. The line of 0, from which the bars start, is always
 * drawn.
 *
 * @param ticks Values written.
 * @param scale Scale of the figures.
 * @param frame Room of the figures.
 * @param write Writes a value.
 * @param setting Settings and colors.
 */
function drawValues(
  ticks: readonly number[],
  scale: NumberScale,
  { top, bottom }: Frame,
  write: (value: number) => string,
  { options, theme }: Setting,
): Shape[] {
  const start = startOfBars(ticks, options.axes.y.scale)
  return ticks.flatMap((value): Shape[] => {
    const x = scale.at(value)
    const line: Shape = {
      name: 'line',
      attributes: { x1: x, x2: x, y1: top, y2: bottom, stroke: theme.line },
    }
    const label = textAt(x, bottom + GAP + FONT_SIZE, write(value), theme.muted, 'middle')
    return [...(options.axes.y.grid || value === start ? [line] : []), label]
  })
}
