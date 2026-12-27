/**
 * Layout: a pure function that turns the figures, the settings and a size into shapes. No browser
 * is needed: the widths of the texts are given.
 */

import type { ValueFormat } from '../contracts/chart'
import type { Size } from '../contracts/options'
import type { Value } from '../contracts/data'
import type { ChartSpec } from '../contracts/spec'
import { type Ends, partialEnds } from '../dates/coverage'
import { ChartError, type ChartMessage } from '../messages'
import type { SettledOptions } from '../settings/schema'
import { LINE, prepareAbscissa, READABLE } from './abscissa'
import { boundsOf, type Frame, type NumberScale, scaleNumbers } from './axes'
import { BETWEEN } from './calendar'
import { drawLines, hasArea } from './lines'
import type { Measure } from './measure'
import type { Model } from './model'
import { isDense } from './reduce'
import { FONT_SIZE, type Scene, type Shape, textAt, type Theme } from './shapes'
import { figureAt, type Layer, layersOf } from './stack'
import { cut, wrap } from './texts'
import { HAIR } from './trace'

/**
 * Room between a value and the axis it names.
 */
const GAP = 8

/**
 * What a layout needs besides the figures.
 */
export interface Setting {
  spec: ChartSpec
  options: SettledOptions
  size: Size
  theme: Theme
  measure: Measure
  format: ValueFormat

  /**
   * Text of a message, for the notes written under the drawing: they follow it into an export.
   */
  describe: (message: ChartMessage) => string
}

/**
 * Places everything a chart draws.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the kind is not drawn by this version, or when the settings do not go
 *     with the figures.
 */
export function layout(model: Model, setting: Setting): Scene {
  const { spec, options, size, theme, measure, format } = setting
  if (spec.kind !== 'lines') throw new ChartError('kind-not-drawn', { kind: spec.kind })
  const { width, height } = size
  const { x: axisX, y: axisY } = options.axes
  const stacked = spec.stack !== undefined
  if (stacked && axisY.scale === 'log') throw new ChartError('log-and-stack')

  const layers = layersOf(model, spec.stack, options.absent)
  const top = axisY.title === '' ? FONT_SIZE / 2 + 2 : LINE + FONT_SIZE / 2 + 4
  const range = (bottom: number) => scaleOrdinate(layers, setting, [bottom, top], height)
  const share = spec.stack === 'shares'
  const { field = '' } = spec.y[0] ?? {}
  const write = (value: number) => format(value, field, share ? 'share' : 'axis')

  // The values of the axis do not depend on its exact height: their width comes first.
  const values = range(Math.max(top + 1, height - 3 * LINE)).ticks(ticksIn(height, share))
  const widest = Math.ceil(Math.max(0, ...values.map((value) => measure(write(value)))))
  const ends = roomAtEnds(model, setting)
  const left = Math.min(Math.max(widest + GAP, ends.left), width / 2)
  const right = Math.max(left + 1, width - ends.right)
  const along = placeAlong(model, options, [left, right])
  const { partial, notes } = tell(model, layers, along.positions, [left, right], setting)
  const written = notes.flatMap(({ text, warning }) =>
    wrap(text, width, measure).map((line) => ({ line, warning })),
  )
  const abscissa = prepareAbscissa({
    model,
    settings: axisX,
    field: spec.x?.field ?? '',
    parts: spec.x?.part !== undefined,
    format,
    measure,
    theme,
    range: [left, right],
    width,
    ...along,
  })
  const foot = abscissa.height + 4 + written.length * LINE
  const bottom = Math.max(top + 1, height - foot)
  const frame: Frame = { left, right, top, bottom }
  const scale = range(bottom)
  const lines = drawLines({
    model,
    layers,
    ...along,
    scale,
    frame,
    ends: partial,
    stacked,
    options,
    theme,
  })
  const title = cut(axisY.title, width, measure)
  return {
    width,
    height,
    shapes: [
      ...(title === '' ? [] : [textAt(0, FONT_SIZE, title, theme.text)]),
      ...drawOrdinate(scale, scale.ticks(ticksIn(height, share)), frame, write, setting),
      ...abscissa.draw(frame),
      ...lines.shapes,
      ...written.map(({ line, warning }, index) => {
        const y = height - 4 - (written.length - 1 - index) * LINE
        return textAt(0, y, line, warning ? theme.warning : theme.muted)
      }),
    ],
    spots: lines.spots,
  }
}

/**
 * Number of values written along the axis of the figures.
 *
 * @param height Height of the drawing.
 * @param share Whether they are shares, which read best by quarters.
 */
function ticksIn(height: number, share: boolean): number {
  const count = Math.max(2, Math.min(6, Math.floor(height / 45)))
  return share ? Math.min(4, count) : count
}

/**
 * Scale of the figures. It starts at 0 when areas are filled, since their height tells the figure.
 *
 * @param layers Figures placed.
 * @param setting Settings.
 * @param positions Lowest and highest positions.
 * @param height Height of the drawing.
 */
function scaleOrdinate(
  layers: readonly Layer[],
  { spec, options }: Setting,
  positions: readonly [number, number],
  height: number,
): NumberScale {
  const settings = options.axes.y
  const path = 'options.axes.y'
  if (spec.stack === 'shares') return shares(scaleNumbers([0, 100], settings, positions, 0, path))
  const log = settings.scale === 'log'
  const drawn = layers.flatMap(({ top }) => boundsOf(log ? positive(top) : top) ?? [])
  const zero = settings.zero || hasArea(options.area, spec.stack !== undefined)
  const bounds = boundsOf(zero && !log ? [0, ...drawn] : drawn)
  return scaleNumbers(bounds, settings, positions, ticksIn(height, false), path)
}

/**
 * Writes the shares by quarters, when the bounds are those of a whole.
 *
 * @param scale Scale of the shares.
 */
function shares(scale: NumberScale): NumberScale {
  return {
    at: scale.at,
    ticks: (count) => {
      const [low, high] = [0, 100].map((share) => scale.ticks(count).includes(share))
      return low && high && count > 2 ? [0, 25, 50, 75, 100] : scale.ticks(count)
    },
  }
}

/**
 * The figures that a logarithmic axis can show.
 *
 * @param figures Figures.
 */
function* positive(figures: readonly (number | null)[]): Generator<number> {
  for (const figure of figures) if (figure !== null && figure > 0) yield figure
}

/**
 * Lines and values of the axis of the figures.
 *
 * @param scale Scale of the figures.
 * @param ticks Values written.
 * @param frame Room of the figures.
 * @param write Writes a value.
 * @param setting Settings and colors.
 */
function drawOrdinate(
  scale: NumberScale,
  ticks: readonly number[],
  frame: Frame,
  write: (value: number) => string,
  { options, theme }: Setting,
): Shape[] {
  return ticks.flatMap((value): Shape[] => {
    const y = scale.at(value)
    const line: Shape = {
      name: 'line',
      attributes: { x1: frame.left, x2: frame.right, y1: y, y2: y, stroke: theme.line },
    }
    const label = textAt(frame.left - GAP, y + FONT_SIZE / 3, write(value), theme.muted, 'end')
    return [...(options.axes.y.grid ? [line] : []), label]
  })
}

/**
 * Room left on both sides for the first and the last texts of X, so that they stand under their
 * point: half of the text, or half of its share of the axis when it is cut or put on several
 * lines. A text turned goes down to the left of its point, which takes room there alone.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
function roomAtEnds(
  { x, placing }: Model,
  { spec, options, size, format, measure }: Setting,
): { left: number; right: number } {
  const { overflow, maxSize } = options.axes.x.labels
  const place = placing.kind === 'dates' ? 'tick' : 'axis'
  const width = (value: Value | undefined) =>
    measure(format(value ?? '—', spec.x?.field ?? '', place))
  const [first, last] = [width(x[0]), width(x.at(-1))]
  const slot = placing.kind === 'texts' ? size.width / x.length : Infinity
  const whole = overflow === 'thin' || slot < READABLE
  const most = Math.min(whole ? Infinity : slot, size.width / 4)
  if (overflow === 'rotate' && first + BETWEEN > slot) {
    return { left: Math.min(first, maxSize) * Math.SQRT1_2 + 2, right: GAP }
  }
  return { left: Math.min(first, most) / 2, right: Math.min(last, most) / 2 + 2 }
}

/**
 * Places the values of X between two positions.
 *
 * @param model Figures.
 * @param options Settings.
 * @param range First and last positions.
 */
function placeAlong(
  { x, placing }: Model,
  options: SettledOptions,
  range: readonly [number, number],
): { positions: number[]; scale: NumberScale } {
  const at = placing.kind === 'texts' ? x.map((_, place) => place) : placing.at
  const numbers = placing.kind === 'numbers'
  const free = { min: null, max: null, scale: 'linear' as const }
  const settings = numbers ? options.axes.x : free
  const middle = (range[0] + range[1]) / 2
  // A value alone stands in the middle, unless the bounds are given.
  if (at.length === 1 && settings.min === null && settings.max === null) {
    return { positions: [middle], scale: { at: () => middle, ticks: () => [at[0] as number] } }
  }
  const drawn = settings.scale === 'log' ? positive(at) : at
  const scale = scaleNumbers(boundsOf(drawn), settings, range, 0, 'options.axes.x')
  return { positions: at.map((place) => scale.at(place)), scale }
}

/**
 * What the drawing leaves out, cuts or shows in part, told under it.
 *
 * @param model Figures.
 * @param layers Figures placed.
 * @param positions Position of each value of X.
 * @param range First and last positions.
 * @param setting Settings and texts.
 */
function tell(
  model: Model,
  layers: readonly Layer[],
  positions: readonly number[],
  range: readonly [number, number],
  setting: Setting,
): { partial: Ends; notes: { text: string; warning: boolean }[] } {
  const { spec, options, format, describe } = setting
  const { x, y } = options.axes
  const { field = '', step, part } = spec.x ?? {}
  const notes = model.notes.map(({ code, count }): ChartMessage => ({ code, values: { count } }))
  const label = (value: string) => format(value, field, 'label')

  let partial: Ends = { first: false, last: false }
  const [first, last] = [model.x[0], model.x.at(-1)]
  const dated = step !== undefined && model.placing.kind === 'dates' && model.extent
  if (dated && typeof first === 'string' && typeof last === 'string') {
    partial = partialEnds([first, last], step, dated)
    const names = [partial.first ? first : '', partial.last && last !== first ? last : '']
    const shown = names.filter((name) => name !== '')
    // A slice alone has no line to dash: it is told in words.
    if (shown.length > 0 && (options.edges === 'full' || model.x.length === 1)) {
      const texts = shown.map(label).join(', ')
      notes.push({ code: 'slices-partial', values: { names: texts } })
    }
    if (options.edges === 'full') partial = { first: false, last: false }
  }

  const logX = x.scale === 'log' && model.placing.kind === 'numbers'
  let below = 0
  let beyond = 0
  const bounded = [x.min, x.max, y.min, y.max].some((bound) => bound !== null)
  if (bounded || logX || y.scale === 'log') {
    model.series.forEach((series, index) => {
      positions.forEach((position, place) => {
        if (figureAt(series, place, options.absent) === null) return
        const top = layers[index]?.top[place] as number
        if (!Number.isFinite(position) || (y.scale === 'log' && top <= 0)) below += 1
        else if (position < range[0] - HAIR || position > range[1] + HAIR) beyond += 1
        else if (top < (y.min ?? -Infinity) || top > (y.max ?? Infinity)) beyond += 1
      })
    })
  }
  if (below > 0) notes.push({ code: 'log-left-out', values: { count: below } })
  if (beyond > 0) notes.push({ code: 'out-of-bounds', values: { count: beyond } })
  if (isDense(positions.length, range[1] - range[0])) {
    notes.push({ code: 'reduced', values: { count: positions.length } })
  }
  const told = notes.map((message) => ({ text: describe(message), warning: true }))
  if (part === undefined || !model.extent) return { partial, notes: told }
  const [from, to] = [model.extent.from, model.extent.to].map((date) => label(date.slice(0, 10)))
  const values = { from: from as string, to: to as string }
  const together = { text: describe({ code: 'dates-together', values }), warning: false }
  return { partial, notes: [together, ...told] }
}

/**
 * A drawing that only tells a message, in place of a chart.
 *
 * @param text Message.
 * @param size Size of the drawing.
 * @param color Color of the text.
 */
export function messageScene(text: string, size: Size, color: string): Scene {
  const { width, height } = size
  const shapes = [textAt(width / 2, height / 2, text, color, 'middle')]
  return { width, height, shapes, spots: [] }
}
