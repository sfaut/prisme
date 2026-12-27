/**
 * Layout of a radar: one spoke per value of X, from the top and clockwise, and one outline per
 * series. The figures go from the center outwards, on the axis of the other kinds: the same
 * bounds, the same scale.
 */

import { given, limitOf } from '../../settings/words'
import { ChartError, type ChartMessage } from '../../messages'
import type { NumberScale } from '../axes'
import { writeX } from '../kinds'
import { colorOf } from '../legend'
import type { Model } from '../model'
import { type Note, writeNotes } from '../notes'
import { scaleOrdinate, ticksIn } from '../ordinate'
import { createRoom } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt, withHalo } from '../shapes'
import { type Layer, layersOf } from '../stack'
import { cut } from '../texts'
import { tellDates } from '../whole'
import { drawOutline } from './outline'

/**
 * Spokes under which there is no shape to compare.
 */
const LEAST = 3

/**
 * Room between the end of a spoke and its name.
 */
const NEAR = 8

/**
 * Room kept above the first spoke for the last value of its axis, under its name.
 */
const OVER = 6

/**
 * Largest share of the width that a name takes.
 */
const WIDEST = 0.28

/**
 * A position in the drawing.
 */
export interface Point {
  x: number
  y: number
}

/**
 * Where a radar stands, for what follows the pointer.
 */
export interface Radar {
  center: Point
  radius: number

  /**
   * Direction of each spoke: where it ends on a circle of radius 1.
   */
  spokes: readonly Point[]
}

/**
 * Places a radar.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When it has fewer than three spokes.
 */
export function layoutRadar(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { spec, options, size, theme, format, above = 0 } = setting
  const count = model.x.length
  if (count < LEAST) throw new ChartError('radar-few', { count })
  const spokes = Array.from({ length: count }, (_, place): Point => {
    const angle = (2 * Math.PI * place) / count - Math.PI / 2
    return { x: Math.cos(angle), y: Math.sin(angle) }
  })
  const layers = layersOf(model, undefined, options.radar.missing)
  // The fixed lines have no place here, and must not stretch the axis.
  const own = { ...setting, options: { ...options, references: [] } }
  const scaleTo = (radius: number) =>
    scaleOrdinate(layers, own, [0, radius], ticksIn(radius * 1.5, false))
  const notes = writeNotes(tell(model, layers, setting), setting)
  const room = { top: above, bottom: Math.max(above + 1, size.height - notes.height) }
  const names = namesOf(model, setting)
  const { center, radius } = placeCenter(spokes, names, room, setting)
  const radar: Radar = { center, radius, spokes }
  const scale = scaleTo(radius)
  const points = layers.map(({ top }) =>
    top.map((figure, place) => pointAt(radar, scale, figure, place)),
  )
  const marks = points.map((own, series) =>
    drawOutline(own, colorOf(model, series, setting), setting),
  )
  const { field = '' } = spec.y[0] ?? {}
  const ticks = scale.ticks(ticksIn(radius * 1.5, false))
  const values = ticks
    .filter((tick) => scale.at(tick) > 1)
    .map((tick) => {
      const y = center.y - scale.at(tick) + FONT_SIZE / 3
      const text = format(tick, field, 'axis')
      return withHalo(textAt(center.x - 5, y, text, theme.muted, 'end'), theme)
    })
  return {
    ...size,
    shapes: [
      ...drawWeb(radar, ticks.map(scale.at), setting),
      ...drawNames(radar, names, setting),
      ...marks.flatMap(({ area }) => area),
      ...marks.flatMap(({ line }) => line),
      ...values,
      ...notes.shapes,
    ],
    spots: points.flatMap((own, series) =>
      own.flatMap((point, place) => (point === null ? [] : [{ ...point, place, series }])),
    ),
    radar,
    plot: {
      model,
      frame: {
        left: center.x - radius,
        right: center.x + radius,
        top: center.y - radius,
        bottom: center.y + radius,
      },
      lying: false,
      stacked: false,
      positions: spokes.map(({ x }) => center.x + x * radius),
      slot: 0,
      heightOf: (series, place) => points[series]?.[place]?.y ?? null,
      valueAt: scale.valueAt,
    },
  }
}

/**
 * Where a figure stands on its spoke, `null` without one; beyond the bounds given, at their edge.
 *
 * @param radar Where the radar stands.
 * @param scale Scale of the figures.
 * @param figure Figure.
 * @param place Its spoke.
 */
function pointAt(
  { center, radius, spokes }: Radar,
  scale: NumberScale,
  figure: number | null,
  place: number,
): Point | null {
  const spoke = spokes[place]
  const far = figure === null ? NaN : scale.at(figure)
  if (spoke === undefined || !Number.isFinite(far)) return null
  const kept = Math.max(0, Math.min(radius, far))
  return { x: center.x + spoke.x * kept, y: center.y + spoke.y * kept }
}

/**
 * Names of the spokes, cut to their room.
 *
 * @param model Figures.
 * @param setting Size and texts.
 */
function namesOf(model: Model, { spec, size, format, measure }: Setting): string[] {
  const { field = '' } = spec.x ?? {}
  return model.x.map((_, place) =>
    cut(
      writeX(model, place, (value) => format(value, field, 'label')),
      size.width * WIDEST,
      measure,
    ),
  )
}

/**
 * Finds the largest radar whose names fit, in the middle of its room.
 *
 * @param spokes Directions of the spokes.
 * @param names Their names.
 * @param room Top and bottom of the room.
 * @param setting Size and texts.
 */
function placeCenter(
  spokes: readonly Point[],
  names: readonly string[],
  { top, bottom }: { top: number; bottom: number },
  { size, measure }: Setting,
): { center: Point; radius: number } {
  const middle = size.width / 2
  const line = NEAR + FONT_SIZE
  const lowest = Math.max(...spokes.map(({ y }) => y))
  const beside = spokes.map(({ x }, place) => {
    const side = Math.abs(x)
    const width = measure(names[place] ?? '')
    return side < 0.1 ? Infinity : (middle - width - NEAR) / side
  })
  const free = bottom - top - 2 * line - OVER
  const high = free / (1 + lowest)
  const radius = Math.max(1, Math.min(high, ...beside))
  const spare = Math.max(0, free - radius * (1 + lowest)) / 2
  return { center: { x: middle, y: top + OVER + line + spare + radius }, radius }
}

/**
 * Draws the spokes, and a ring at each value written.
 *
 * @param radar Where the radar stands.
 * @param rings Distances of the rings from the center.
 * @param setting Settings and colors.
 */
function drawWeb(
  { center, radius, spokes }: Radar,
  rings: readonly number[],
  { options, theme }: Setting,
): Shape[] {
  const at = (far: number) =>
    spokes.map(({ x, y }) => `${center.x + x * far},${center.y + y * far}`)
  const line = { fill: 'none', stroke: theme.axis }
  const shown = options.axes.y.grid ? rings.filter((ring) => ring > 1 && ring < radius - 1) : []
  return [
    ...[...shown, radius].map((ring): Shape => ({
      name: 'path',
      attributes: { d: `M${at(ring).join('L')}Z`, ...line },
    })),
    {
      name: 'path',
      attributes: {
        d: at(radius)
          .map((end) => `M${center.x},${center.y}L${end}`)
          .join(''),
        ...line,
      },
    },
  ]
}

/**
 * Writes the names around the spokes; one that would cover another is left out, and stays in the
 * tooltip.
 *
 * @param radar Where the radar stands.
 * @param names Names of the spokes.
 * @param setting Texts and colors.
 */
function drawNames(
  { center, radius, spokes }: Radar,
  names: readonly string[],
  { theme, measure }: Setting,
): Shape[] {
  const room = createRoom()
  return spokes.flatMap((spoke, place): Shape[] => {
    const name = names[place] ?? ''
    const width = measure(name)
    const x = center.x + spoke.x * (radius + NEAR)
    // The name of the top stands on its base line, that of the bottom hangs under it.
    const y =
      center.y +
      spoke.y * (radius + NEAR) +
      (FONT_SIZE * (1 + spoke.y)) / 2 -
      1 -
      (place === 0 ? OVER : 0)
    const anchor = Math.abs(spoke.x) < 0.1 ? 'middle' : spoke.x > 0 ? 'start' : 'end'
    const left = anchor === 'middle' ? x - width / 2 : anchor === 'start' ? x : x - width
    const box = { left, right: left + width, top: y - FONT_SIZE + 1, bottom: y + 2 }
    return room.take([box]) < 0 ? [] : [textAt(x, y, name, theme.text, anchor)]
  })
}

/**
 * What a radar must tell: what it leaves out, and too many spokes to compare.
 *
 * @param model Figures.
 * @param layers Figures placed.
 * @param setting Settings and texts.
 */
function tell(model: Model, layers: readonly Layer[], setting: Setting): Note[] {
  const { options, describe } = setting
  const { min, max, scale } = options.axes.y
  const [low, high] = [given(min) ?? -Infinity, given(max) ?? Infinity]
  const figures = layers.flatMap(({ top }) => top.filter((figure) => figure !== null))
  const below = scale === 'log' ? figures.filter((figure) => figure <= 0).length : 0
  const beyond = figures.filter(
    (figure) => (scale !== 'log' || figure > 0) && (figure < low || figure > high),
  ).length
  const messages: ChartMessage[] = [
    ...model.notes.map(({ code, count }) => ({ code, values: { count } })),
    ...(below > 0 ? [{ code: 'log-left-out', values: { count: below } }] : []),
    ...(beyond > 0 ? [{ code: 'axes-beyond-bounds', values: { count: beyond } }] : []),
    ...(model.x.length > limitOf(options.crowdedAbove)
      ? [{ code: 'crowded', values: { count: model.x.length } }]
      : []),
  ]
  const { together, partial } = tellDates([model.x[0], model.x.at(-1)], model.extent, setting)
  return [
    ...together,
    ...messages.map((message) => ({ text: describe(message), warning: true })),
    ...partial,
  ]
}
