/**
 * Layout: a pure function that turns the figures, the settings and a size into shapes. No browser
 * is needed: the widths of the texts are given.
 */

import { given } from '../settings/words'
import type { Bin } from '../contracts/data'
import type { Size } from '../contracts/options'
import { ChartError } from '../messages'
import { LINE_HEIGHT, prepareXAxis } from './xAxis'
import { placeBars, placeLines, roomAtEnds } from './along'
import type { Frame } from './axes'
import { drawBars } from './bar/bars'
import { placeBins } from './histogram/bins'
import type { Figures } from './figures'
import { layoutSankey } from './sankey/layout'
import { layoutFunnel } from './funnel/layout'
import { prepareHeadings } from './headings'
import { drawLines } from './line/lines'
import { hasBars, textOfX } from './kinds'
import { drawLabels, roomForLabels } from './labels'
import { entriesOf, prepareLegend } from './legend'
import { entriesOfGauge, layoutGauge, legendOfGauge } from './gauge/layout'
import { layoutHeatmap } from './heatmap/layout'
import { layoutUnit } from './unit/layout'
import { entriesOfUnits } from './unit/parts'
import { layoutHorizontalBars } from './bar/horizontalBars'
import { type Model, move } from './model'
import { layoutPie } from './pie/layout'
import { notesOf, drawNotes } from './notes'
import { drawYAxis, scaleYAxis, ticksIn } from './yAxis'
import { plotOf } from './plot'
import { layoutRanking } from './ranking/layout'
import { layoutRadar } from './radar/layout'
import { drawReferences, placeReferences } from './references'
import { createRoom } from './room'
import { GAP, type Setting } from './setting'
import { FONT_SIZE, type Scene, textAt } from './shapes'
import { layersOf, missingIn } from './stack'
import { cut } from './texts'

export type { Setting } from './setting'

type Kind = Setting['spec']['kind']

/**
 * Places everything a chart draws.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the settings do not go with the figures.
 */
export function layout(model: Figures, setting: Setting): Scene {
  const { spec, size } = setting
  if ('root' in model) return layoutPie(model, setting)
  if ('flows' in model) return layoutSankey(model, setting)
  if ('ranks' in model) return layoutRanking(model, setting)
  const headings = prepareHeadings(setting)
  const entriesOfKind: Partial<Record<Kind, typeof entriesOf>> = {
    gauge: entriesOfGauge,
    unit: entriesOfUnits,
    heatmap: () => [],
  }
  const series = (entriesOfKind[spec.kind] ?? entriesOf)(model, setting)
  const entries = spec.kind === 'gauge' ? legendOfGauge(model, setting) : series
  const legend = prepareLegend(entries, { ...setting, above: headings.height })
  const { top, right, bottom } = legend.inset
  const inner: Setting = {
    ...setting,
    size: { width: size.width - right, height: size.height - bottom },
    above: headings.height + top,
  }
  const layouts: Partial<Record<Kind, typeof layoutUpright>> = {
    radar: layoutRadar,
    funnel: layoutFunnel,
    gauge: layoutGauge,
    unit: layoutUnit,
    heatmap: layoutHeatmap,
  }
  const own = layouts[spec.kind]
  const settled = own === undefined ? settleKind(model, inner) : { model, setting: inner }
  const scene = (own ?? layoutUpright)(settled.model, settled.setting)
  const label = summaryOf(settled.model, setting)
  return {
    ...scene,
    ...size,
    label,
    series,
    shapes: [...headings.shapes, ...legend.shapes, ...scene.shapes],
  }
}

/**
 * Says what a chart shows, in a sentence.
 *
 * @param model Figures.
 * @param setting What is drawn, and texts.
 */
function summaryOf(model: Model, setting: Setting): string {
  const { series, x } = model
  const { spec, options, format, describe } = setting
  const write = (place: number) =>
    textOfX(model, place, (value) => format(value, spec.x?.field ?? '', 'label'))
  const names = series.map(({ name }) => name).join(', ')
  const values = { names, first: write(0), last: write(x.length - 1) }
  const headings = [options.title.text, options.subtitle.text].filter((text) => text !== '')
  return [...headings, describe({ code: `${spec.kind}-summary`, values })].join('. ')
}

/**
 * Settles what each kind changes on X: bins stand between their bounds in a histogram, unless
 * the empty ones are left out.
 *
 * @param model Figures.
 * @param setting Settings.
 */
function settleKind(model: Model, setting: Setting): { model: Model; setting: Setting } {
  const { spec } = setting
  if (spec.kind === 'line') return { model, setting }
  const bins = spec.kind === 'histogram' && spec.x?.part === undefined ? binsOf(model) : null
  if (bins === null || spec.x?.bins?.empty === 'omit') return settleBars(model, setting)
  return { model: { ...model, bins, placing: { kind: 'bins', bins } }, setting }
}

/**
 * Bins of numbers, `null` for anything else. Those of figures already computed start at their
 * value of X, all of the smallest width found.
 *
 * @param model Figures.
 */
function binsOf({ bins, placing }: Model): Bin[] | null {
  if (placing.kind !== 'numbers') return null
  if (bins !== undefined) return bins
  const { at } = placing
  const widths = at.slice(1).map((from, index) => from - (at[index] as number))
  const width = widths.reduce((least, one) => Math.min(least, one), Infinity)
  const size = Number.isFinite(width) ? width : 1
  return at.map((from) => ({ from, to: Number((from + size).toPrecision(15)) }))
}

/**
 * Settles what bars change on X: numbers are categories, those beyond the bounds given left out.
 *
 * @param model Figures.
 * @param setting Settings.
 */
function settleBars(model: Model, setting: Setting): { model: Model; setting: Setting } {
  if (model.placing.kind !== 'numbers') return { model, setting }
  const { x, y } = setting.options.axes
  const { at } = model.placing
  const [low, high] = [given(x.min) ?? -Infinity, given(x.max) ?? Infinity]
  const inside = (value: number) => value >= low && value <= high
  const places = [...at.keys()].filter((place) => inside(at[place] as number))
  const count = at.length - places.length
  const notes = count === 0 ? model.notes : [...model.notes, { code: 'axes-beyond-bounds', count }]
  const axes = {
    x: { ...x, min: 'auto' as const, max: 'auto' as const, scale: 'linear' as const },
    y,
  }
  return {
    model: { ...move(model, places), notes },
    setting: { ...setting, options: { ...setting.options, axes } },
  }
}

/**
 * Places the lines and the upright bars; the horizontal ones have a layout of their own.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the settings do not go with the figures.
 */
function layoutUpright(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { spec, options, size, theme, measure, format, above = 0 } = setting
  const { width, height } = size
  const { x: axisX, y: axisY } = options.axes
  const stacked = spec.stack !== undefined
  if (stacked && axisY.scale === 'log') throw new ChartError('log-and-stack')

  const layers = layersOf(model, spec.stack, missingIn(setting))
  const bars = hasBars(spec)
  if (spec.kind === 'bar' && spec.direction === 'horizontal')
    return layoutHorizontalBars(model, layers, setting)
  const top = above + (axisY.title === '' ? FONT_SIZE / 2 + 2 : LINE_HEIGHT + FONT_SIZE / 2 + 4)
  const labels = roomForLabels(model, setting, false)
  const range = (bottom: number) => {
    const sides = [
      bottom - labels.low,
      Math.min(top + labels.high, bottom - labels.low - 1),
    ] as const
    return scaleYAxis(layers, setting, sides, ticksIn(height - above, false))
  }
  const share = spec.stack === 'share'
  const { field = '' } = spec.y[0] ?? {}
  const write = (value: number) => format(value, field, share ? 'share' : 'axis')

  // The values of the axis do not depend on its exact height: their width comes first.
  const values = range(Math.max(top + 1, height - 3 * LINE_HEIGHT)).ticks(
    ticksIn(height - above, share),
  )
  const widest = Math.ceil(Math.max(0, ...values.map((value) => measure(write(value)))))
  const ends = roomAtEnds(model, setting)
  const left = Math.min(Math.max(widest + GAP, ends.left), width / 2)
  const right = Math.max(left + 1, width - ends.right)
  const sides: [number, number] = [left, right]
  const { placing } = model
  const along =
    placing.kind === 'bins'
      ? placeBins(placing.bins, axisX, spec.x?.bins, sides)
      : bars
        ? placeBars(model, sides)
        : placeLines(model, options, sides)
  const { placed, outside } = placeReferences(model, along, sides, setting)
  const { partial, notes } = notesOf(model, layers, along, sides, setting, outside)
  const written = drawNotes(notes, setting)
  const xAxis = prepareXAxis({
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
  const foot = xAxis.height + 4 + written.height
  const bottom = Math.max(top + 1, height - foot)
  const frame: Frame = { left, right, top, bottom }
  const scale = range(bottom)
  const common = { model, layers, scale, ends: partial, stacked, options }
  const marks = bars
    ? drawBars({
        ...common,
        along,
        limits: [top, bottom],
        horizontal: false,
        touching: spec.kind === 'histogram',
        pixel: setting.pixel,
      })
    : drawLines({ ...common, positions: along.positions, frame, theme })
  const room = createRoom()
  const fixed = drawReferences(placed, scale.at, frame, false, room, setting)
  const { spots } = marks
  const figures = drawLabels({ model, layers, spots, frame, horizontal: false, room }, setting)
  const title = cut(axisY.title, width, measure)
  return {
    width,
    height,
    shapes: [
      ...(title === '' ? [] : [textAt(0, above + FONT_SIZE, title, theme.text)]),
      ...drawYAxis(scale, scale.ticks(ticksIn(height - above, share)), frame, write, setting),
      ...xAxis.draw(frame),
      ...marks.shapes,
      ...fixed,
      ...figures,
      ...written.shapes,
    ],
    spots,
    plot: plotOf({ model, layers, frame, along, scale, horizontal: false, stacked }),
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
  return { width, height, shapes, spots: [], series: [], plot: null }
}
