/**
 * Values written beside the marks: all of them, the last of each series, or its lowest and highest.
 * A value that would cover another one is left out, unless the settings keep it.
 */

import { boundsOf, type Frame } from './axes'
import { textColorOn } from './ink'
import { colorOf } from './legend'
import type { Model } from './model'
import { boxOf } from './references'
import type { Box, Room } from './room'
import type { Setting } from './setting'
import { FONT_SIZE, type Shape, type Spot, textAt, withHalo } from './shapes'
import { hasBars } from './kinds'
import type { Layer } from './stack'

/**
 * Room above the highest mark and under the lowest one, for the values written there.
 */
const HEIGHT = 16

/**
 * What the values are written from.
 */
export interface LabelsInput {
  model: Model
  layers: readonly Layer[]
  spots: readonly Spot[]
  frame: Frame
  horizontal: boolean
  room: Room
}

/**
 * Whether the values are written inside the bars of a stack.
 *
 * @param setting What is drawn.
 */
function isInside({ spec }: Setting): boolean {
  return hasBars(spec) && spec.stack !== undefined
}

/**
 * Room to leave beyond the marks for their values, on the side of the low figures and on that of
 * the high ones.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 * @param horizontal Whether the figures go along the width.
 */
export function roomForLabels(
  model: Model,
  setting: Setting,
  horizontal: boolean,
): { low: number; high: number } {
  const { show } = setting.options.valueLabels
  if (show === 'none' || isInside(setting)) return { low: 0, high: 0 }
  const own = model.series.map(({ values, field }) => ({ bounds: boundsOf(values), field }))
  const negative = own.some(({ bounds }) => bounds !== null && bounds[0] < 0)
  const log = setting.options.axes.y.scale === 'log'
  const low = hasBars(setting.spec) ? negative && !log : show === 'extremes'
  if (!horizontal) return { low: low ? HEIGHT : 0, high: HEIGHT }
  const widths = own.flatMap(({ bounds, field }) =>
    (bounds ?? []).map((value) => setting.measure(setting.format(value, field, 'label'))),
  )
  const widest = Math.min(setting.size.width / 4, Math.max(0, ...widths) + 8)
  return { low: low ? widest : 0, high: widest }
}

/**
 * Writes the values asked for.
 *
 * @param input Marks drawn.
 * @param setting Settings and texts.
 */
export function drawLabels(input: LabelsInput, setting: Setting): Shape[] {
  const { model, layers, spots, room } = input
  const { spec, options, measure, format, theme } = setting
  const { show, overlap } = options.valueLabels
  if (show === 'none') return []
  const valueOf = ({ series, place }: Spot) => model.series[series]?.values[place] ?? 0
  const own = model.series.map((): Spot[] => [])
  for (const spot of spots) own[spot.series]?.push(spot)
  return own.flatMap((list) => {
    const lowest = extremeOf(list, (a, b) => valueOf(a) < valueOf(b))
    const highest = extremeOf(list, (a, b) => valueOf(a) > valueOf(b))
    const last = extremeOf(list, (a, b) => a.place > b.place)
    const chosen = show === 'all' ? list : show === 'last' ? [last] : [highest, lowest]
    return [...new Set(chosen)].flatMap((spot) => {
      if (spot === undefined) return []
      const { series, place } = spot
      const layer = layers[series]
      const part = Math.abs((layer?.top[place] ?? 0) - (layer?.base[place] ?? 0))
      const { field = '' } = model.series[series] ?? {}
      const text =
        spec.stack === 'share'
          ? format(part, field, 'share')
          : format(valueOf(spot), field, 'label')
      const width = measure(text)
      if (isInside(setting)) {
        const color = colorOf(model, series, setting)
        return writeInside(text, width, spot, color, input, setting)
      }
      const under = show === 'extremes' && spot === lowest && lowest !== highest
      const places = placesOf(spot, width, valueOf(spot) < 0, under, input, setting)
      const boxes = places.map(({ x, y }) => boxOf(x, y, width))
      let found = room.take(boxes)
      if (found < 0 && overlap === 'hide') return []
      if (found < 0) {
        found = 0
        room.force(boxes[0] as Box)
      }
      const { x, y } = places[found] as { x: number; y: number }
      return [withHalo(textAt(x, y, text, theme.text), theme)]
    })
  })
}

/**
 * The first mark that beats the others.
 *
 * @param spots Marks.
 * @param beats Whether a mark beats another.
 */
function extremeOf(spots: readonly Spot[], beats: (a: Spot, b: Spot) => boolean): Spot | undefined {
  let best = spots[0]
  for (const spot of spots) if (best !== undefined && beats(spot, best)) best = spot
  return best
}

/**
 * Writes a value in the middle of a bar of a stack, when the bar can hold it.
 *
 * @param text Value.
 * @param width Its width.
 * @param spot Bar.
 * @param color Color of the bar.
 * @param input Room of the texts.
 * @param setting Settings and colors.
 */
function writeInside(
  text: string,
  width: number,
  { box }: Spot,
  color: string,
  { room }: LabelsInput,
  { options, theme, ink = textColorOn }: Setting,
): Shape[] {
  if (box === undefined) return []
  const fits = box.right - box.left >= width + 2 && box.bottom - box.top >= FONT_SIZE + 3
  const keep = options.valueLabels.overlap === 'keep'
  if (!fits && !keep) return []
  const [x, y] = [(box.left + box.right) / 2, (box.top + box.bottom) / 2 + FONT_SIZE / 3]
  const place = boxOf(x - width / 2, y, width)
  if (keep) room.force(place)
  else if (room.take([place]) < 0) return []
  const over = ink(color)
  const shape = textAt(x, y, text, over ?? theme.text, 'middle')
  return [over === null ? withHalo(shape, theme) : shape]
}

/**
 * Places where a value can be written, the best first.
 *
 * @param spot Mark.
 * @param width Width of the value.
 * @param negative Whether the figure is below 0.
 * @param under Whether the value goes under its point.
 * @param input Room of the figures.
 * @param setting What is drawn.
 */
function placesOf(
  { x, y, box }: Spot,
  width: number,
  negative: boolean,
  under: boolean,
  { frame, horizontal }: LabelsInput,
  { size }: Setting,
): { x: number; y: number }[] {
  const within = (left: number) => Math.max(frame.left, Math.min(size.width - width, left))
  if (horizontal && box !== undefined) {
    const left = negative ? box.left - 6 - width : box.right + 6
    return [{ x: Math.max(0, Math.min(size.width - width, left)), y: y + FONT_SIZE / 3 }]
  }
  const left = within(x - width / 2)
  if (box !== undefined) return [{ x: left, y: negative ? box.bottom + 13 : box.top - 5 }]
  const [above, below] = [y - 8, y + 17]
  const low = below <= frame.bottom
  if (under) return [{ x: left, y: below }]
  return [{ x: left, y: above }, ...(low ? [{ x: left, y: below }] : [])]
}
