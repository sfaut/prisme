/**
 * Layout of a heatmap: one cell per value of X and per series, or per day of a calendar. Its color
 * tells its figure, and the strip tells the colors.
 */

import { ChartError } from '../../messages'
import type { Model } from '../model'
import { type Note, drawNotes } from '../notes'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from '../shapes'
import { notesOfDates } from '../whole'
import { placeCalendar } from './calendar'
import { type Cell, drawCells } from './cells'
import { placeGrid } from './grid'
import { drawStrip } from './strip'
import { heatmapSurface } from './surface'
import { tonesOf } from './tones'

/**
 * Places a heatmap.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When a calendar has series, or no days.
 */
export function layoutHeatmap(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { spec, options, size, theme, describe, above = 0 } = setting
  const { heatmap } = options
  const calendar = heatmap.layout === 'calendar'
  if (calendar && spec.series !== undefined) throw new ChartError('heatmap-calendar-series')
  const values: number[] = []
  let missing = false
  for (const { values: own, empty } of model.series) {
    own.forEach((value, place) => {
      if (value === null || empty[place] === true) missing = true
      else values.push(value)
    })
  }
  const tones = tonesOf(values, setting)
  const beyond = values.filter((value) => value < tones.low || value > tones.high).length
  const dates = notesOfDates([model.x[0], model.x.at(-1)], model.extent, setting)
  const warn = (code: string, count: number): Note[] =>
    count > 0 ? [{ text: describe({ code, values: { count } }), warning: true }] : []
  const notes = drawNotes(
    [
      ...dates.together,
      ...model.notes.flatMap(({ code, count }) => warn(code, count)),
      ...warn('heatmap-beyond-bounds', beyond),
      ...dates.partial,
    ],
    setting,
  )
  const bottom = Math.max(above + 1, size.height - notes.height)
  const strip = drawStrip(tones, missing, bottom, setting)
  const room = {
    left: 0,
    right: size.width - strip.inset.right,
    top: above + strip.inset.top,
    bottom: Math.max(above + strip.inset.top + 1, bottom - strip.inset.bottom),
  }
  const { cells, texts } = (calendar ? placeCalendar : placeGrid)(model, room, setting)
  const shape = calendar && heatmap.shape === 'hexagon' ? 'square' : heatmap.shape
  const [full, empty] = [
    cells.filter(({ value }) => value !== null),
    cells.filter(({ value }) => value === null),
  ]
  const nothing = { color: theme.axis, opacity: 0.6 }
  return {
    ...size,
    shapes: [
      ...strip.shapes,
      ...drawCells(empty, () => nothing, shape, heatmap.cornerRadius),
      ...drawCells(full, ({ value }) => tones.toneOf(value as number), shape, heatmap.cornerRadius),
      ...writeValues(full, tones.toneOf, setting),
      ...texts,
      ...notes.shapes,
    ],
    spots: [],
    plot: null,
    own: heatmapSurface({ cells, model, tones, strip, shape }, setting),
  }
}

/**
 * Writes the figures in their cells, those that have room.
 *
 * @param cells Cells with a figure.
 * @param toneOf Tone of a figure.
 * @param setting Settings and texts.
 */
function writeValues(
  cells: readonly Cell[],
  toneOf: (value: number) => { color: string; opacity: number },
  { spec, options, measure, format, ink, theme }: Setting,
): Shape[] {
  if (options.valueLabels.show === 'none') return []
  const { field = '' } = spec.y[0] ?? {}
  return cells.flatMap(({ left, top, width, height, value }) => {
    const text = format(value as number, field, 'label')
    const tight = height < FONT_SIZE || measure(text) > width - 2
    if (tight && options.valueLabels.overlap === 'hide') return []
    const { color, opacity } = toneOf(value as number)
    const own = ink?.(color, opacity) ?? theme.text
    return [textAt(left + width / 2, top + height / 2 + FONT_SIZE / 3, text, own, 'middle')]
  })
}
