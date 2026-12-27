/**
 * Layout: a pure function that turns the figures, the settings and a size into shapes. No browser
 * is needed: the widths of the texts are given.
 */

import type { ValueFormat } from '../contracts/chart'
import type { Value } from '../contracts/data'
import type { Size } from '../contracts/options'
import type { ChartSpec } from '../contracts/spec'
import { ChartError } from '../messages'
import type { SettledOptions } from '../settings/schema'
import { drawFigures, drawLabels, type Frame, roomOfFigures, scaleFigures } from './axes'
import { drawLines, positionsOf } from './lines'
import type { Measure } from './measure'
import type { Model } from './model'
import { FONT_SIZE, type Scene, textAt, type Theme } from './shapes'

/**
 * Height of a line of text.
 */
const LINE = Math.round(FONT_SIZE * 1.5)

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
   * Notes written under the drawing: they follow it into an export.
   */
  notes: readonly string[]
}

/**
 * Places everything a chart draws.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When the kind is not drawn by this version.
 */
export function layout(model: Model, setting: Setting): Scene {
  const { spec, options, size, theme, measure, format, notes } = setting
  if (spec.kind !== 'lines') throw new ChartError('kind-not-drawn', { kind: spec.kind })
  const { width, height } = size
  const { field = '' } = spec.y[0] ?? {}
  const write = (value: number) => format(value, field, 'axis')
  const top = FONT_SIZE / 2 + 2
  const bottom = Math.max(top + 1, height - LINE - 4 - notes.length * LINE)
  const scale = scaleFigures(model, options.axes.y, top, bottom)
  const left = Math.min(roomOfFigures(scale, bottom - top, write, measure), width / 2)
  const labels = model.x.map((x) => labelOf(x, spec.x?.field ?? '', format))
  const right = Math.max(left + 1, width - Math.min(40, measure(labels.at(-1) ?? '') / 2 + 2))
  const frame: Frame = { left, right, top, bottom }
  const positions = positionsOf(model.x.length, frame)
  const lines = drawLines(model, positions, scale, options)
  return {
    width,
    height,
    shapes: [
      ...drawFigures(scale, frame, options.axes.y.grid, write, theme),
      ...drawLabels(labels, positions, frame, width, measure, theme),
      ...lines.shapes,
      ...notes.map((note, index) =>
        textAt(left, height - 4 - (notes.length - 1 - index) * LINE, note, theme.warning),
      ),
    ],
    spots: lines.spots,
  }
}

/**
 * Writes a value of X.
 *
 * @param value Value, `null` when the data has none.
 * @param field Its column.
 * @param format Writes a value.
 */
function labelOf(value: Value, field: string, format: ValueFormat): string {
  return value === null ? '—' : format(value, field, 'axis')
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
