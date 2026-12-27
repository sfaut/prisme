/**
 * Layout of a gauge: one figure on a dial, by an arc or by a needle, or one ring per value, all on
 * the same bounds.
 */

import { given } from '../../settings/words'
import { ChartError } from '../../messages'
import type { CompleteOptions } from '../../settings/schema'
import { extentOfArc, type Point, polar, traceArc } from '../arc'
import type { Entry } from '../legend'
import type { Model } from '../model'
import { type Note, drawNotes } from '../notes'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from '../shapes'
import { cut } from '../texts'
import { notesOfDates } from '../whole'
import { dialBoundsOf, type Ring, ringsOf } from './dial'
import { gaugeSurface } from './surface'

/**
 * Part of the radius taken by one ring, and by several.
 */
const ONE = 0.26
const SEVERAL = 0.7

/**
 * Between two rings, as a share of their pitch.
 */
const APART = 0.25

/**
 * Between the dial and what is written around it.
 */
const NEAR = 8

/**
 * Thickness of the zones around the ring, and what parts them from it.
 */
const ZONE = 5
const PARTED = 3

/**
 * Turn beyond which the dial goes under its center, and leaves room there.
 */
const OPEN = 200

/**
 * Least height kept under the axis of a needle for its figure and its name.
 */
const UNDER_NEEDLE = 52

/**
 * The figure of a needle on a half dial, as shares of the inner radius: its distance to the axis,
 * and its size, up to `LARGEST` pixels.
 */
const FIGURE_AWAY = 0.08
const FIGURE_SIZE = 0.2
const LARGEST = 48

/**
 * Between the baselines of the figure and of the name under it.
 */
const NAME_AWAY = FONT_SIZE + 6

/**
 * Turn from which the names of the rings stand in the quarter left empty.
 */
const QUARTER = 270

/**
 * Where the rings stand, for what follows the pointer.
 */
export interface Dial {
  center: Point
  from: number
  sweep: number
  bounds: readonly [number, number]
  rings: readonly (Ring & { inner: number; outer: number })[]
}

/**
 * Height taken under the axis of a needle by its figure and its name, which grow with the dial.
 *
 * @param inner Inner radius of the dial.
 */
function heightUnderNeedle(inner: number): number {
  const figure = Math.max(FONT_SIZE, Math.min(inner * FIGURE_SIZE, LARGEST))
  return Math.max(UNDER_NEEDLE, inner * FIGURE_AWAY + figure + NAME_AWAY + FONT_SIZE / 3)
}

/**
 * Whether the names of the rings are written at their start, in the quarter that they leave.
 *
 * @param count Number of rings.
 * @param sweep Turn of the dial.
 */
function namesInside(count: number, sweep: number): boolean {
  return count > 1 && sweep <= QUARTER && sweep > 180
}

/**
 * Names of the rings, with their colors.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
export function entriesOfGauge(model: Model, setting: Setting): Entry[] {
  return ringsOf(model, setting).map(({ name, label, color }) => ({ name, label, color }))
}

/**
 * Names of the legend: those of the rings, when nothing else writes them.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
export function legendOfGauge(model: Model, setting: Setting): Entry[] {
  const rings = entriesOfGauge(model, setting)
  const { sweep } = setting.options.gauge
  return rings.length < 2 || namesInside(rings.length, sweep) ? [] : rings
}

/**
 * Places a gauge.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When a needle is asked for several figures.
 */
export function layoutGauge(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { options, size, theme, measure, format, describe, above = 0 } = setting
  const { gauge } = options
  const all = ringsOf(model, setting)
  if (gauge.shape === 'needle' && all.length > 1) {
    throw new ChartError('gauge-needle', { count: all.length })
  }
  const bounds = dialBoundsOf(all, setting)
  const [min, max] = bounds
  const beyond = all.filter(({ value }) => value !== null && (value < min || value > max)).length
  const dates = notesOfDates([model.x[0], model.x.at(-1)], model.extent, setting)
  const without = all.filter(({ value }) => value === null).length
  const warn = (code: string, count: number): Note[] =>
    count > 0 ? [{ text: describe({ code, values: { count } }), warning: true }] : []
  const notes = drawNotes(
    [
      ...dates.together,
      ...model.notes.flatMap(({ code, count }) => warn(code, count)),
      ...warn('value-missing', without),
      ...warn('gauge-beyond-bounds', beyond),
      ...dates.partial,
    ],
    setting,
  )
  const alone = all.length === 1
  const inside = namesInside(all.length, gauge.sweep)
  const { sweep } = gauge
  const from = alone || sweep <= 180 ? -sweep / 2 : 0
  const { field = '' } = all[0] ?? {}
  const write = (value: number) => format(value, field, 'axis')
  const labels = alone && gauge.targets.some(({ label }) => label !== '')
  const written = gauge.ticks ? ticksOf(bounds) : []
  // What is written around the dial, on each side.
  const wide = Math.max(
    0,
    ...written.map((tick) => measure(write(tick))),
    ...(labels
      ? gauge.targets.map(({ label = '' }) => Math.min(measure(label), size.width / 4))
      : []),
  )
  const around =
    gauge.ticks || labels ? { x: wide + NEAR + 4, y: FONT_SIZE + NEAR } : { x: 2, y: 2 }
  const needle = gauge.shape === 'needle'
  const ends = !gauge.ticks && sweep < 360
  const share = given(gauge.thickness) ?? (alone ? ONE : SEVERAL)
  const extent = extentOfArc(from, from + sweep)
  if (gauge.rounded) {
    // The rounded ends go beyond the dial.
    for (const angle of [from, from + sweep]) {
      const end = polar({ x: 0, y: 0 }, 1 - share / 2, angle)
      const cap = share / 2 / all.length
      extent.bottom = Math.max(extent.bottom, end.y + cap)
      extent.left = Math.min(extent.left, end.x - cap)
      extent.right = Math.max(extent.right, end.x + cap)
    }
  }
  const top = above + around.y
  const width = Math.max(1, size.width - 2 * around.x)
  const heightOver = (under: number) =>
    Math.max(1, size.height - notes.height - around.y - under - top)
  const radiusOver = (under: number) =>
    Math.max(
      4,
      Math.min(
        width / (extent.right - extent.left),
        heightOver(under) / (extent.bottom - extent.top),
      ),
    )
  // The bounds stand under the ends of the dial, and the figure of a needle under its axis: its
  // height is that of the largest dial, which can only be reduced by it.
  const underEnds = ends && !inside ? FONT_SIZE + NEAR : 0
  const under =
    needle && gauge.value && sweep <= OPEN
      ? Math.max(underEnds, heightUnderNeedle(radiusOver(UNDER_NEEDLE) * (1 - share)))
      : underEnds
  const radius = radiusOver(under)
  const center = {
    x: around.x + (width - radius * (extent.right + extent.left)) / 2,
    y: top + (heightOver(under) - radius * (extent.bottom + extent.top)) / 2,
  }
  const zoned = gauge.zones.length > 0 && gauge.shape === 'arc'
  const outside = zoned ? radius - ZONE - PARTED : radius
  const thick = outside * share
  const pitch = thick / Math.max(1, all.length)
  const space = alone ? 0 : pitch * APART
  const rings = all.map((ring, index) => {
    const outer = outside - index * pitch
    return { ...ring, color: colorIn(gauge.zones, ring), inner: outer - pitch + space, outer }
  })
  const dial: Dial = { center, from, sweep, bounds, rings }
  const angleOf = (value: number) =>
    from + (sweep * (Math.max(min, Math.min(max, value)) - min)) / (max - min)
  const band = (
    inner: number,
    outer: number,
    start: number,
    end: number,
    color: string,
    round = false,
  ): Shape[] =>
    end - start < 0.01
      ? []
      : [
          {
            name: 'path',
            attributes: {
              d: traceArc(center, (inner + outer) / 2, start, end),
              fill: 'none',
              stroke: color,
              'stroke-width': outer - inner,
              ...(round ? { 'stroke-linecap': 'round' } : {}),
            },
          },
        ]
  // The ends of a rounded arc go beyond it: its figure stays at the middle of the round.
  const shapes: Shape[] = []
  const zones = (inner: number, outer: number) =>
    gauge.zones.flatMap((zone) =>
      band(inner, outer, angleOf(zone.from), angleOf(zone.to), zone.color),
    )
  if (needle) {
    const [ring] = rings
    const { inner = 0, outer = radius } = ring ?? {}
    shapes.push(...band(inner, outer, from, from + sweep, theme.axis), ...zones(inner, outer))
  } else {
    if (zoned) shapes.push(...zones(radius - ZONE, radius))
    for (const { inner, outer, value, color } of rings) {
      shapes.push(...band(inner, outer, from, from + sweep, theme.axis, gauge.rounded))
      if (value !== null) {
        const zero = angleOf(Math.max(min, Math.min(max, 0)))
        const end = angleOf(value)
        const [start, stop] = zero < end ? [zero, end] : [end, zero]
        shapes.push(...band(inner, outer, start, stop, color, gauge.rounded))
      }
    }
  }
  const innermost = rings.at(-1)?.inner ?? 0
  for (const tick of written) {
    const angle = angleOf(tick)
    const [a, b] = [polar(center, radius + 2, angle), polar(center, radius + 6, angle)]
    shapes.push(
      { name: 'line', attributes: { x1: a.x, y1: a.y, x2: b.x, y2: b.y, stroke: theme.muted } },
      aroundAt(dial, radius + NEAR + 2, angle, write(tick), theme.muted),
    )
  }
  for (const { at, label = '', color = 'auto' } of gauge.targets) {
    if (at < min || at > max) continue
    const angle = angleOf(at)
    const [a, b] = [polar(center, innermost - 3, angle), polar(center, radius + 3, angle)]
    const stroke = given(color) ?? theme.text
    const mark = { x1: a.x, y1: a.y, x2: b.x, y2: b.y, 'stroke-width': 2.5, stroke }
    shapes.push({ name: 'line', attributes: { ...mark, stroke: theme.surface, 'stroke-width': 5 } })
    shapes.push({ name: 'line', attributes: mark })
    if (alone && label !== '') {
      const text = cut(label, size.width / 4, measure)
      shapes.push(aroundAt(dial, radius + NEAR + 2, angle, text, theme.text))
    }
  }
  if (inside) shapes.push(...writeNames(dial, setting))
  if (ends) {
    const middle = (innermost + outside) / 2
    const cap = gauge.rounded ? (outside - innermost) / 2 / all.length : 0
    const away = cap + FONT_SIZE / 2 + 6
    for (const [angle, value, side] of [
      [from, min, -1],
      [from + sweep, max, 1],
    ] as const) {
      // The names of the rings stand where the dial starts.
      if (inside && side < 0) continue
      const { x, y } = polar(center, middle, angle)
      const turn = (angle * Math.PI) / 180
      const [across, down] = [Math.cos(turn) * side * away, Math.sin(turn) * side * away]
      shapes.push(textAt(x + across, y + down + FONT_SIZE / 3, write(value), theme.muted, 'middle'))
    }
  }
  const [only] = rings
  if (alone && only !== undefined) {
    if (needle && only.value !== null) {
      shapes.push(
        ...drawNeedle(center, (only.inner + only.outer) / 2, angleOf(only.value), setting),
      )
    }
    if (gauge.value) shapes.push(...writeValue(dial, setting))
  }
  return {
    ...size,
    shapes: [...shapes, ...notes.shapes],
    spots: [],
    plot: null,
    own: gaugeSurface(dial, setting),
  }
}

/**
 * Color of a ring: that of the zone that holds its figure, if any.
 *
 * @param zones Zones.
 * @param ring Ring.
 */
function colorIn(zones: CompleteOptions['gauge']['zones'], { value, color }: Ring): string {
  if (value === null) return color
  // A figure on a bound belongs to the zone that starts there.
  const own = zones.findLast(({ from, to }) => value >= from && value <= to)
  return own?.color ?? color
}

/**
 * Values written along the dial: its bounds, and round ones between them.
 *
 * @param bounds Bounds of the dial.
 */
function ticksOf([min, max]: readonly [number, number]): number[] {
  const rough = (max - min) / 6
  const power = 10 ** Math.floor(Math.log10(rough))
  const step = ([1, 2, 5, 10].find((one) => one * power >= rough) ?? 10) * power
  const ticks: number[] = []
  for (let tick = Math.ceil(min / step) * step; tick <= max + step * 1e-6; tick += step) {
    ticks.push(Number(tick.toPrecision(12)))
  }
  return ticks
}

/**
 * A text around the dial, on the side where it stands.
 *
 * @param dial Dial.
 * @param radius Distance to its center.
 * @param angle Angle.
 * @param text Text.
 * @param color Its color.
 */
function aroundAt(dial: Dial, radius: number, angle: number, text: string, color: string): Shape {
  const { x, y } = polar(dial.center, radius, angle)
  const side = Math.sin((angle * Math.PI) / 180)
  const anchor = side > 0.2 ? 'start' : side < -0.2 ? 'end' : 'middle'
  const down = (1 - Math.cos((angle * Math.PI) / 180)) / 2
  return textAt(x, y + FONT_SIZE * 0.8 * down, text, color, anchor)
}

/**
 * Writes the name of each ring before its start, with its figure.
 *
 * @param dial Dial.
 * @param setting Texts and colors.
 */
function writeNames({ center, rings }: Dial, { theme, measure, format }: Setting): Shape[] {
  const [first] = rings
  if (first === undefined || first.outer - first.inner < FONT_SIZE - 3) return []
  return rings.map(({ label, value, field, inner, outer }) => {
    const figure = value === null ? '–' : format(value, field, 'label')
    const room = center.x - NEAR - measure(`  ${figure}`)
    const y = center.y - (inner + outer) / 2 + FONT_SIZE / 3
    return {
      ...textAt(center.x - NEAR, y, '', theme.text, 'end'),
      text: `${cut(label, room, measure)}  ${figure}`,
    }
  })
}

/**
 * Writes the figure in the middle, as large as the ring allows, and its name under it.
 *
 * @param dial Dial.
 * @param setting Settings and texts.
 */
function writeValue({ center, rings, sweep }: Dial, setting: Setting): Shape[] {
  const { options, theme, measure, format } = setting
  const [ring] = rings
  if (ring === undefined) return []
  const { inner, value, field, label } = ring
  const text = value === null ? '–' : format(value, field, 'label')
  const needle = options.gauge.shape === 'needle'
  const open = sweep > OPEN
  const room = inner * (needle ? 1 : 1.5)
  const size = Math.max(
    FONT_SIZE,
    Math.min(
      inner * (needle ? (open ? 0.3 : FIGURE_SIZE) : 0.5),
      LARGEST,
      (FONT_SIZE * room) / Math.max(1, measure(text) * 1.1),
    ),
  )
  // A dial opened under its center writes over it; a needle leaves the center to its axis.
  const base = needle
    ? center.y + (open ? inner * 0.62 : inner * FIGURE_AWAY + size)
    : center.y + (open ? size / 3 : -4)
  const figure = textAt(center.x, base, text, theme.text, 'middle')
  const small = cut(label, inner * 1.5, measure)
  const under = inner > 3 * FONT_SIZE && label !== ''
  return [
    { ...figure, attributes: { ...figure.attributes, 'font-size': size, 'font-weight': 600 } },
    ...(under ? [textAt(center.x, base + NAME_AWAY, small, theme.muted, 'middle')] : []),
  ]
}

/**
 * Draws the needle, from its axis to the middle of the ring.
 *
 * @param center Center.
 * @param length Length.
 * @param angle Angle.
 * @param setting Colors.
 */
function drawNeedle(center: Point, length: number, angle: number, { theme }: Setting): Shape[] {
  const half = Math.max(2, length * 0.045)
  const corner = (radius: number, side: number, width: number) => {
    const at = polar(center, radius, angle)
    const { x, y } = polar(at, width * side, angle + 90)
    return `${x},${y}`
  }
  const corners = [
    corner(0, -1, half),
    corner(length, -1, 1),
    corner(length, 1, 1),
    corner(0, 1, half),
  ]
  const d = `M${corners.join('L')}Z`
  const outline = { stroke: theme.surface, 'stroke-width': 3, 'stroke-linejoin': 'round' }
  return [
    // The outline stays under the needle, whose tip is thinner than it.
    { name: 'path', attributes: { d, fill: theme.surface, ...outline } },
    { name: 'path', attributes: { d, fill: theme.text } },
    { name: 'circle', attributes: { cx: center.x, cy: center.y, r: half * 1.8, fill: theme.text } },
    {
      name: 'circle',
      attributes: { cx: center.x, cy: center.y, r: half * 0.7, fill: theme.surface },
    },
  ]
}
