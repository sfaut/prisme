/**
 * Legend: the name of each series beside its color, above, under or at the right of the figures,
 * which leave it its room. It is part of the drawing, and follows it into an export.
 */

import type { Model } from './model'
import { paint } from './paint'
import type { Setting } from './setting'
import { FONT_SIZE, type Shape, textAt } from './shapes'
import { cut } from './texts'

/**
 * Height of a line of the legend, side of a square of color, and gaps around it.
 */
const ROW = 20
const SQUARE = 10
const NEAR = 6
const APART = 16

/**
 * Largest shares of the drawing that the legend takes, in height and in width.
 */
const HIGHEST = 0.3
const WIDEST = 0.3

/**
 * Height under which a drawing keeps all its room for the figures.
 */
const LEAST = 100

/**
 * Room taken on the sides of the figures.
 */
export interface Inset {
  top: number
  right: number
  bottom: number
}

/**
 * A name of the legend, with its color.
 */
export interface Entry {
  name: string
  label: string
  color: string

  /**
   * Of the color. Default: 1.
   */
  opacity?: number
}

/**
 * A name placed, with its color; without one, it counts the names left out.
 */
interface Item {
  x: number
  y: number
  text: string
  entry: Entry | null
}

/**
 * Names of the series, with their colors.
 *
 * @param model Figures.
 * @param setting Settings.
 */
export function entriesOf(model: Model, setting: Setting): Entry[] {
  return model.series.map(({ name, label }, index) => ({
    name,
    label,
    color: colorOf(model, index, setting),
  }))
}

/**
 * Prepares the legend: the room it takes, and its shapes.
 *
 * @param entries Names, with their colors.
 * @param setting Settings, size and texts.
 */
export function prepareLegend(
  entries: readonly Entry[],
  setting: Setting,
): { inset: Inset; shapes: Shape[] } {
  const { options, size, above = 0 } = setting
  const { place, singleSeries } = options.legend
  const none = { inset: { top: 0, right: 0, bottom: 0 }, shapes: [] }
  if (place === 'none' || entries.length < (singleSeries ? 1 : 2) || size.height - above < LEAST)
    return none
  if (place === 'right') return besideFigures(entries, setting)
  const { items, rows } = inRows(entries, setting)
  const height = rows * ROW + 4
  const top = place === 'top' ? above : size.height - rows * ROW
  return {
    inset: { ...none.inset, [place]: height },
    shapes: items.flatMap((item) => drawItem({ ...item, y: item.y + top }, setting)),
  }
}

/**
 * Names one after another, on as many rows as they need, up to a share of the height.
 *
 * @param entries Names, with their colors.
 * @param setting Settings, size and texts.
 */
function inRows(entries: readonly Entry[], setting: Setting): { items: Item[]; rows: number } {
  const { size, measure, above = 0 } = setting
  const most = Math.max(1, Math.floor(((size.height - above) * HIGHEST) / ROW))
  const count = entries.length
  const items: Item[] = []
  let [x, row] = [0, 0]
  for (const [index, entry] of entries.entries()) {
    const text = cut(entry.label, size.width - SQUARE - NEAR, measure)
    const width = SQUARE + NEAR + measure(text)
    if (x > 0 && x + width > size.width) [x, row] = [0, row + 1]
    // The last row keeps room to count the names that do not fit.
    const more = index < count - 1 ? APART + measure(`+${count - index}`) : 0
    if (row >= most || (row === most - 1 && x > 0 && x + width + more > size.width)) {
      const last = items.at(-1)
      const after = last === undefined ? 0 : last.x + SQUARE + NEAR + measure(last.text) + APART
      const y = last?.y ?? 0
      items.push({ x: after, y, text: `+${count - index}`, entry: null })
      break
    }
    items.push({ x, y: row * ROW, text, entry })
    x += width + APART
  }
  return { items, rows: Math.min(row, most - 1) + 1 }
}

/**
 * Names one under another, at the right of the figures, around the middle of the drawing.
 *
 * @param entries Names, with their colors.
 * @param setting Settings, size and texts.
 */
function besideFigures(
  entries: readonly Entry[],
  setting: Setting,
): { inset: Inset; shapes: Shape[] } {
  const { size, measure, above = 0 } = setting
  const height = size.height - above
  const count = entries.length
  const most = Math.max(1, Math.floor(height / ROW))
  const kept = count > most ? most - 1 : count
  const room = size.width * WIDEST - SQUARE - NEAR
  const texts = entries.slice(0, kept).map(({ label }) => cut(label, room, measure))
  const width = SQUARE + NEAR + Math.ceil(Math.max(0, ...texts.map(measure)))
  const x = size.width - width
  const lines = kept + (kept < count ? 1 : 0)
  const top = above + Math.max(0, (height - lines * ROW) / 2)
  const items = texts.map((text, index): Item => {
    return { x, y: top + index * ROW, text, entry: entries[index] ?? null }
  })
  if (kept < count) items.push({ x, y: top + kept * ROW, text: `+${count - kept}`, entry: null })
  return {
    inset: { top: 0, right: width + APART, bottom: 0 },
    shapes: items.flatMap((item) => drawItem(item, setting)),
  }
}

/**
 * Color of a series.
 *
 * @param model Figures.
 * @param index Place of the series.
 * @param setting Settings.
 */
export function colorOf(
  model: Model,
  index: number,
  { options }: Pick<Setting, 'options'>,
): string {
  const { color = 0, name = '' } = model.series[index] ?? {}
  return paint(options, color, name)
}

/**
 * Draws a name and its square.
 *
 * @param item Name placed.
 * @param setting Colors.
 */
function drawItem({ x, y, text, entry }: Item, { theme }: Setting): Shape[] {
  const line = y + ROW / 2 + FONT_SIZE / 3
  if (entry === null) return [textAt(x, line, text, theme.muted)]
  const square: Shape = {
    name: 'rect',
    attributes: {
      x,
      y: y + (ROW - SQUARE) / 2,
      width: SQUARE,
      height: SQUARE,
      rx: 1,
      fill: entry.color,
      ...((entry.opacity ?? 1) < 1 ? { 'fill-opacity': entry.opacity ?? 1 } : {}),
    },
  }
  return [square, textAt(x + SQUARE + NEAR, line, text, theme.text)]
}
