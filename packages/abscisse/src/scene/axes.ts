/**
 * Room and drawing of the axes: the labels are measured, and the figures take the room left.
 */

import { scaleLinear, type ScaleLinear } from 'd3-scale'

import type { SettledOptions } from '../settings/schema'
import type { Measure } from './measure'
import type { Model } from './model'
import { FONT_SIZE, type Shape, textAt, type Theme } from './shapes'

/**
 * Room between a label and what it names.
 */
const GAP = 8

/**
 * Least room between two labels of X.
 */
const BETWEEN = 12

/**
 * The room of the figures, in pixels.
 */
export interface Frame {
  left: number
  right: number
  top: number
  bottom: number
}

/**
 * The scale of the figures, on round values.
 *
 * @param model Figures.
 * @param options Settings of the axis of the figures.
 * @param top Highest position.
 * @param bottom Lowest position.
 */
export function scaleFigures(
  model: Model,
  options: SettledOptions['axes']['y'],
  top: number,
  bottom: number,
): ScaleLinear<number, number> {
  let lowest = Infinity
  let highest = -Infinity
  for (const { values } of model.series) {
    for (const value of values) {
      if (value === null) continue
      lowest = Math.min(lowest, value)
      highest = Math.max(highest, value)
    }
  }
  // Without a figure, or with one alone, the axis still needs two bounds.
  if (lowest > highest) [lowest, highest] = [0, 1]
  if (lowest === highest) [lowest, highest] = [Math.min(lowest, 0), Math.max(highest, 0) || 1]
  const scale = scaleLinear([lowest, highest], [bottom, top]).nice(ticksIn(bottom - top))
  const [from = 0, to = 1] = scale.domain()
  return scale.domain([options.min ?? from, options.max ?? to])
}

/**
 * Number of values shown on the axis of the figures.
 *
 * @param height Height of the axis.
 */
export function ticksIn(height: number): number {
  return Math.max(2, Math.min(6, Math.floor(height / 40)))
}

/**
 * Lines and values of the axis of the figures.
 *
 * @param scale Scale of the figures.
 * @param frame Room of the figures.
 * @param grid Whether the lines are drawn.
 * @param write Writes a value.
 * @param theme Colors.
 */
export function drawFigures(
  scale: ScaleLinear<number, number>,
  frame: Frame,
  grid: boolean,
  write: (value: number) => string,
  theme: Theme,
): Shape[] {
  return scale.ticks(ticksIn(frame.bottom - frame.top)).flatMap((value): Shape[] => {
    const y = scale(value)
    const line: Shape = {
      name: 'line',
      attributes: { x1: frame.left, x2: frame.right, y1: y, y2: y, stroke: theme.line },
    }
    const label = textAt(frame.left - GAP, y + FONT_SIZE / 3, write(value), theme.muted, 'end')
    return [...(grid ? [line] : []), label]
  })
}

/**
 * Room of the widest value of the axis of the figures.
 *
 * @param scale Scale of the figures.
 * @param height Height of the axis.
 * @param write Writes a value.
 * @param measure Measures a text.
 */
export function roomOfFigures(
  scale: ScaleLinear<number, number>,
  height: number,
  write: (value: number) => string,
  measure: Measure,
): number {
  const widths = scale.ticks(ticksIn(height)).map((value) => measure(write(value)))
  return Math.ceil(Math.max(0, ...widths)) + GAP
}

/**
 * Labels of X under the figures: all of them, or one in two and so on when they do not fit, each
 * kept within the drawing.
 *
 * @param labels Labels, in the order of X.
 * @param positions Position of each one.
 * @param frame Room of the figures.
 * @param width Width of the drawing.
 * @param measure Measures a text.
 * @param theme Colors.
 */
export function drawLabels(
  labels: readonly string[],
  positions: readonly number[],
  frame: Frame,
  width: number,
  measure: Measure,
  theme: Theme,
): Shape[] {
  const widest = labels.reduce((most, label) => Math.max(most, measure(label)), 0)
  const slot = (frame.right - frame.left) / Math.max(1, labels.length - 1)
  const every = Math.max(1, Math.ceil((widest + BETWEEN) / Math.max(slot, 0.001)))
  return labels.flatMap((label, index) => {
    if (index % every !== 0) return []
    const half = measure(label) / 2
    const x = Math.max(half, Math.min(width - half, positions[index] as number))
    return [textAt(x, frame.bottom + GAP + FONT_SIZE, label, theme.muted, 'middle')]
  })
}
