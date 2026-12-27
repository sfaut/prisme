/**
 * Layout: a pure function that turns the figures, the settings and a size into shapes. No browser
 * is needed: the widths of the texts are given.
 */

import type { Size } from '../contracts/options'
import { ChartError } from '../messages'
import { LINE, prepareAbscissa } from './abscissa'
import { placeBars, placeLines, roomAtEnds } from './along'
import type { Frame } from './axes'
import { drawBars } from './bars'
import { drawLines } from './lines'
import { layoutLying } from './lying'
import { type Model, move } from './model'
import { tell } from './notes'
import { drawOrdinate, scaleOrdinate, ticksIn } from './ordinate'
import { GAP, type Setting } from './setting'
import { FONT_SIZE, type Scene, textAt } from './shapes'
import { layersOf } from './stack'
import { cut, wrap } from './texts'

export type { Setting } from './setting'

/**
 * Places everything a chart draws.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the kind is not drawn by this version, or when the settings do not go
 *     with the figures.
 */
export function layout(model: Model, setting: Setting): Scene {
  const { kind } = setting.spec
  if (kind === 'lines') return layoutUpright(model, setting)
  if (kind !== 'bars') throw new ChartError('kind-not-drawn', { kind })
  if (setting.options.axes.y.scale === 'log') throw new ChartError('log-and-bars')
  const bars = settleBars(model, setting)
  return layoutUpright(bars.model, bars.setting)
}

/**
 * Settles what bars change in the settings: they start at 0, which bounds cannot leave out, and
 * numbers on X are categories, those beyond the bounds given left out.
 *
 * @param model Figures.
 * @param setting Settings.
 */
function settleBars(model: Model, setting: Setting): { model: Model; setting: Setting } {
  const { x, y } = setting.options.axes
  const notes = [...model.notes]
  const min = y.min !== null && y.min > 0 ? null : y.min
  const max = y.max !== null && y.max < 0 ? null : y.max
  if (min !== y.min || max !== y.max) notes.push({ code: 'bars-from-zero', count: 0 })
  let kept = model
  if (model.placing.kind === 'numbers') {
    const { at } = model.placing
    const inside = (value: number) => value >= (x.min ?? -Infinity) && value <= (x.max ?? Infinity)
    const places = [...at.keys()].filter((place) => inside(at[place] as number))
    if (places.length < at.length) {
      notes.push({ code: 'out-of-bounds', count: at.length - places.length })
      kept = move(model, places)
    }
  }
  const axes = {
    x: { ...x, min: null, max: null, scale: 'linear' as const },
    y: { ...y, min, max },
  }
  return {
    model: { ...kept, notes },
    setting: { ...setting, options: { ...setting.options, axes } },
  }
}

/**
 * Places the lines and the upright bars; the lying ones have a layout of their own.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the settings do not go with the figures.
 */
function layoutUpright(model: Model, setting: Setting): Scene {
  const { spec, options, size, theme, measure, format } = setting
  const { width, height } = size
  const { x: axisX, y: axisY } = options.axes
  const stacked = spec.stack !== undefined
  if (stacked && axisY.scale === 'log') throw new ChartError('log-and-stack')

  const layers = layersOf(model, spec.stack, options.absent)
  const bars = spec.kind === 'bars'
  if (bars && spec.direction === 'horizontal') return layoutLying(model, layers, setting)
  const top = axisY.title === '' ? FONT_SIZE / 2 + 2 : LINE + FONT_SIZE / 2 + 4
  const range = (bottom: number) =>
    scaleOrdinate(layers, setting, [bottom, top], ticksIn(height, false))
  const share = spec.stack === 'shares'
  const { field = '' } = spec.y[0] ?? {}
  const write = (value: number) => format(value, field, share ? 'share' : 'axis')

  // The values of the axis do not depend on its exact height: their width comes first.
  const values = range(Math.max(top + 1, height - 3 * LINE)).ticks(ticksIn(height, share))
  const widest = Math.ceil(Math.max(0, ...values.map((value) => measure(write(value)))))
  const ends = roomAtEnds(model, setting)
  const left = Math.min(Math.max(widest + GAP, ends.left), width / 2)
  const right = Math.max(left + 1, width - ends.right)
  const sides: [number, number] = [left, right]
  const along = bars ? placeBars(model, sides) : placeLines(model, options, sides)
  const { partial, notes } = tell(model, layers, along, sides, setting)
  const written = notes.flatMap(({ text, warning }) =>
    wrap(text, width, measure).map((line) => ({ line, warning })),
  )
  const abscissa = prepareAbscissa({
    model,
    settings: axisX,
    field: spec.x?.field ?? '',
    parts: bars || spec.x?.part !== undefined,
    format,
    measure,
    theme,
    range: sides,
    width,
    ...along,
  })
  const foot = abscissa.height + 4 + written.length * LINE
  const bottom = Math.max(top + 1, height - foot)
  const frame: Frame = { left, right, top, bottom }
  const scale = range(bottom)
  const common = { model, layers, scale, ends: partial, stacked, options }
  const marks = bars
    ? drawBars({ ...common, along, limits: [top, bottom], lying: false })
    : drawLines({ ...common, positions: along.positions, frame, theme })
  const title = cut(axisY.title, width, measure)
  return {
    width,
    height,
    shapes: [
      ...(title === '' ? [] : [textAt(0, FONT_SIZE, title, theme.text)]),
      ...drawOrdinate(scale, scale.ticks(ticksIn(height, share)), frame, write, setting),
      ...abscissa.draw(frame),
      ...marks.shapes,
      ...written.map(({ line, warning }, index) => {
        const y = height - 4 - (written.length - 1 - index) * LINE
        return textAt(0, y, line, warning ? theme.warning : theme.muted)
      }),
    ],
    spots: marks.spots,
  }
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
