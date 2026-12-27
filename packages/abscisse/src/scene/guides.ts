/**
 * Guides that follow the pointer: a band or a line at the value of X, a line at its height, the
 * points read, and the values written on the axes.
 */

import { colorOf } from './legend'
import type { Reading } from './reading'
import type { Setting } from './setting'
import { hasBars, textOfX } from './kinds'
import { FONT_SIZE, type Plot, type Shape, textAt } from './shapes'

/**
 * Drawing of the guides: what goes under the figures, and what goes over them.
 */
export interface Guides {
  under: Shape[]
  over: Shape[]
}

/**
 * Draws the guides of a reading.
 *
 * @param plot Drawing.
 * @param reading Place read.
 * @param pointer Position along the axis of the figures.
 * @param setting Settings and colors.
 */
export function drawGuides(
  plot: Plot,
  { place, series }: Reading,
  pointer: number,
  setting: Setting,
): Guides {
  const { frame, horizontal, model, slot } = plot
  const { spec, options, theme, format } = setting
  const { x: guideX, y: guideY } = options.guides
  const at = plot.positions[place] ?? 0
  const bars = hasBars(spec)
  const under: Shape[] = []
  const over: Shape[] = []

  const kind = guideX.line === 'auto' ? (bars ? 'band' : 'solid') : guideX.line
  if (kind === 'band')
    under.push(band(at, Math.max(1, plot.widthAt?.(place) ?? slot), plot, theme.text))
  else if (kind !== 'none') over.push(line(at, horizontal, kind, plot, theme.muted))

  const [low, high] = horizontal ? [frame.left, frame.right] : [frame.top, frame.bottom]
  const height = Math.max(low, Math.min(high, pointer))
  if (guideY.line !== 'none' && guideY.line !== 'auto')
    over.push(line(height, !horizontal, guideY.line, plot, theme.muted))
  if (!bars) over.push(...points(plot, place, series, setting))

  if (guideX.label) {
    const text = textOfX(model, place, (value) => format(value, spec.x?.field ?? '', 'label'))
    over.push(
      ...(horizontal ? leftBadge(text, at, plot, setting) : bottomBadge(text, at, plot, setting)),
    )
  }
  if (guideY.label) {
    const place = spec.stack === 'share' ? 'share' : 'axis'
    const text = format(rounded(plot, height), spec.y[0]?.field ?? '', place)
    const draw = horizontal ? bottomBadge : leftBadge
    over.push(...draw(text, height, plot, setting))
  }
  return { under, over }
}

/**
 * Value at a position, with the digits that a pixel can tell.
 *
 * @param plot Drawing.
 * @param position Position along the axis of the figures.
 */
function rounded({ valueAt }: Plot, position: number): number {
  const value = valueAt(position)
  const step = Math.abs(valueAt(position + 1) - value)
  const digits = step > 0 ? Math.max(0, Math.min(12, -Math.floor(Math.log10(step)))) : 0
  return Number(value.toFixed(digits))
}

/**
 * A band over the room of a value of X.
 *
 * @param at Middle of the band.
 * @param width Its width.
 * @param plot Drawing.
 * @param color Its color.
 */
function band(at: number, width: number, { frame, horizontal }: Plot, color: string): Shape {
  const { left, right, top, bottom } = frame
  const [start, end] = horizontal ? [top, bottom] : [left, right]
  const from = Math.max(start, at - width / 2)
  const size = Math.max(0, Math.min(end, at + width / 2) - from)
  const place = horizontal
    ? { x: left, y: from, width: right - left, height: size }
    : { x: from, y: top, width: size, height: bottom - top }
  return { name: 'rect', attributes: { ...place, fill: color, 'fill-opacity': 0.08 } }
}

/**
 * A line across the figures.
 *
 * @param at Its position.
 * @param flat Whether it goes along the width.
 * @param kind Solid or dashed.
 * @param plot Drawing.
 * @param color Its color.
 */
function line(at: number, flat: boolean, kind: string, { frame }: Plot, color: string): Shape {
  const { left, right, top, bottom } = frame
  const ends = flat
    ? { x1: left, x2: right, y1: at, y2: at }
    : { x1: at, x2: at, y1: top, y2: bottom }
  const attributes = { ...ends, stroke: color }
  return {
    name: 'line',
    attributes: kind === 'dashed' ? { ...attributes, 'stroke-dasharray': '4 4' } : attributes,
  }
}

/**
 * The points read, on each line.
 *
 * @param plot Drawing.
 * @param place Place read.
 * @param pointed Series pointed.
 * @param setting Settings and colors.
 */
function points(plot: Plot, place: number, pointed: number, setting: Setting): Shape[] {
  const { model, frame } = plot
  const alone = setting.options.tooltip.trigger === 'mark'
  return model.series.flatMap((_, series): Shape[] => {
    const y = plot.heightOf(series, place)
    if (y === null || y < frame.top - 0.01 || y > frame.bottom + 0.01) return []
    if (alone && series !== pointed) return []
    const fill = colorOf(model, series, setting)
    const ring = { stroke: setting.theme.surface, 'stroke-width': 2 }
    return [
      {
        name: 'circle',
        attributes: { cx: plot.positions[place] ?? 0, cy: y, r: 4.5, fill, ...ring },
      },
    ]
  })
}

/**
 * Height of a value written on an axis, and room around it.
 */
const BADGE = 18
const SIDE = 5

/**
 * A value on the axis at the bottom.
 *
 * @param text Value.
 * @param at Its position.
 * @param plot Drawing.
 * @param setting Colors and texts.
 */
function bottomBadge(text: string, at: number, { frame }: Plot, setting: Setting): Shape[] {
  const width = setting.measure(text) + 2 * SIDE
  const x = Math.max(0, Math.min(setting.size.width - width, at - width / 2))
  return badge(text, x, frame.bottom + 4, width, setting)
}

/**
 * A value on the axis at the left.
 *
 * @param text Value.
 * @param at Its position.
 * @param plot Drawing.
 * @param setting Colors and texts.
 */
function leftBadge(text: string, at: number, { frame }: Plot, setting: Setting): Shape[] {
  const width = setting.measure(text) + 2 * SIDE
  return badge(text, Math.max(0, frame.left - 3 - width), at - BADGE / 2, width, setting)
}

/**
 * A value over an axis, in the colors of the tooltip.
 *
 * @param text Value.
 * @param x Left side.
 * @param y Top.
 * @param width Width.
 * @param setting Colors.
 */
function badge(text: string, x: number, y: number, width: number, { theme }: Setting): Shape[] {
  return [
    { name: 'rect', attributes: { x, y, width, height: BADGE, rx: 3, fill: theme.tooltipSurface } },
    textAt(x + SIDE, y + BADGE / 2 + FONT_SIZE / 3, text, theme.tooltipText),
  ]
}
