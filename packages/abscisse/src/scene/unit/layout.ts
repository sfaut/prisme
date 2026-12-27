/**
 * Layout of units: one mark for one unit, or for a number of them, the marks of each part in its
 * color. With series, one drawing per value of X, all with marks of the same size.
 */

import { given } from '../../settings/words'
import type { ChartMessage } from '../../messages'
import type { Point } from '../arc'
import type { Model } from '../model'
import { type Note, drawNotes } from '../notes'
import type { Box } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt } from '../shapes'
import { cut } from '../texts'
import { notesOfDates } from '../whole'
import { gridOf } from '../grid'
import { drawMarks } from './marks'
import { funnelOf, linesOf, outlineOf, turned } from './outline'
import { type UnitPart, type Tile, type Units, unitsOf } from './parts'
import {
  columnsFor,
  inGrid,
  inGroup,
  inOutline,
  inSeats,
  type Places,
  radiusOfGroup,
} from './places'
import { unitSurface } from './surface'

/**
 * Between two drawings, and height of a title.
 */
const APART = 20
const TITLE = FONT_SIZE + 8

/**
 * A part placed: its marks, and their size.
 */
export interface DrawnPart extends UnitPart {
  tile: Tile
  points: Point[]
  size: number
  shapes: Shape[]

  /**
   * What is written of it: its name and its figure, and the title of its drawing.
   */
  labels: Shape[]
}

/**
 * Places units.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 * @throws ChartError When a figure cannot be counted.
 */
export function layoutUnit(model: Model, setting: Setting): Omit<Scene, 'series'> {
  const { size, options, id = 'abscisse', above = 0, pixel } = setting
  const units = unitsOf(model, setting)
  const notes = drawNotes(notesOf(model, units, setting), setting)
  const room = {
    left: 0,
    right: size.width,
    top: above + 2,
    bottom: Math.max(above + 3, size.height - notes.height - 4),
  }
  const { shape, gap, layout } = options.unit
  const grid = gridOf(pixel)
  const apart = layout === 'columns' || layout === 'groups'
  const placed = (apart ? placeApart : placeTogether)(units, room, setting)
  const parts = placed.map(({ points, pitch, part, tile, labels }, index): DrawnPart => {
    // Squares stand on the pixels of the screen: their gaps are all the same.
    const square = shape === 'square' && pitch >= 3
    const side = square
      ? Math.max(grid.line(1), pitch - (gap === 0 ? 0 : grid.line(pitch * gap)))
      : Math.max(0.5, pitch * (1 - gap))
    const own = square
      ? points.map(({ x, y }) => ({
          x: grid.near(x - side / 2) + side / 2,
          y: grid.near(y - side / 2) + side / 2,
        }))
      : points
    const shapes = drawMarks(own, side, part.color, shape, `${id}-mark-${index}`)
    return { ...part, tile, points, size: pitch, shapes, labels }
  })
  return {
    ...size,
    shapes: [
      ...parts.flatMap(({ shapes }) => shapes),
      // The parts of a drawing share its title.
      ...new Set(parts.flatMap(({ labels }) => labels)),
      ...notes.shapes,
    ],
    spots: [],
    plot: null,
    own: unitSurface(parts, room, setting),
  }
}

/**
 * A part and its marks.
 */
interface Placed {
  part: UnitPart
  tile: Tile
  points: Point[]
  pitch: number
  labels: Shape[]
}

/**
 * Part of the circle that the seats take, in degrees, and their hole, as a share of the radius.
 */
const SEATS = { circle: { sweep: 360, hole: 0.18 }, 'half-circle': { sweep: 180, hole: 0.36 } }

/**
 * Cuts a room into equal ones, as large as they can be.
 *
 * @param count Number of rooms.
 * @param room Room.
 * @param title Height kept for a title.
 */
function split(count: number, room: Box, title: number): Box[] {
  const [width, height] = [room.right - room.left, room.bottom - room.top]
  const sizeWith = (columns: number) => {
    const rows = Math.ceil(count / columns)
    return {
      wide: (width - (columns - 1) * APART) / columns,
      high: (height - (rows - 1) * APART * 0.6) / rows,
    }
  }
  let [columns, best] = [1, -Infinity]
  for (let one = 1; one <= count; one += 1) {
    const { wide, high } = sizeWith(one)
    const side = Math.min(wide, high - title)
    if (side > best + 1e-9) [columns, best] = [one, side]
  }
  const { wide, high } = sizeWith(columns)
  return Array.from({ length: count }, (_, index) => {
    const left = room.left + (index % columns) * (wide + APART)
    const top = room.top + Math.floor(index / columns) * (high + APART * 0.6)
    return { left, right: left + wide, top, bottom: top + Math.max(1, high) }
  })
}

/**
 * Number of marks of a drawing.
 *
 * @param tile Drawing.
 */
const countOf = ({ parts }: Tile) => parts.reduce((all, { marks }) => all + marks, 0)

/**
 * Places the parts of each drawing one after another in one shape.
 *
 * @param units Drawings.
 * @param room Room.
 * @param setting Settings and texts.
 */
function placeTogether({ tiles }: Units, room: Box, setting: Setting): Placed[] {
  const { options, theme, measure } = setting
  const { layout, marksPerRow: asked, by, rotation } = options.unit
  const titled = tiles.some(({ title }) => title !== '')
  const rooms = split(tiles.length, room, titled ? TITLE : 0)
  const most = Math.max(1, ...tiles.map(countOf))
  const inner = rooms.map((one) => ({ ...one, top: one.top + (titled ? TITLE : 0) }))
  const [first = room] = inner
  const [wide, high] = [first.right - first.left, Math.max(1, first.bottom - first.top)]
  const seated = layout === 'circle' || layout === 'half-circle'
  const fill = options.unit.fill === 'auto' ? (seated ? 'right' : 'down') : options.unit.fill
  const columns =
    given(asked) ?? (by === 'share' ? Math.min(10, most) : columnsFor(most, wide, high))
  const frame = { columns: Math.min(columns, most), rows: Math.ceil(most / columns) }
  const rough = Math.min(wide / frame.columns, high / frame.rows)
  const pitch = rough >= 3 ? gridOf(setting.pixel).down(rough) : rough
  let place: (marks: number, own: Box, smaller: Box) => Places
  if (seated) {
    const usual = SEATS[layout]
    const { sweep, hole, rows } = options.unit
    const seats = {
      sweep: given(sweep) ?? usual.sweep,
      hole: given(hole) ?? usual.hole,
      rows: given(rows),
      rotation,
      fill,
    }
    place = (marks, _, smaller) => inSeats(marks, smaller, seats)
  } else if (layout === 'grid') {
    place = (marks, own) => inGrid(marks, own, frame, pitch, fill)
  } else {
    const { neckWidth, neckHeight, shape } = options.unit
    const { path, viewBox } =
      layout === 'funnel'
        ? { path: funnelOf(neckWidth, neckHeight), viewBox: [0, 0, 100, 100] }
        : outlineOf(layout as Parameters<typeof outlineOf>[0])
    const outline = turned(linesOf(path), viewBox, rotation)
    const even = shape === 'square'
    place = (marks, _, smaller) => inOutline(marks, outline.lines, outline.box, smaller, fill, even)
  }
  return tiles.flatMap((tile, index) => {
    const own = inner[index] as Box
    const marks = countOf(tile)
    // Fewer marks take a smaller shape: a mark stands for as much everywhere.
    const scale = Math.sqrt(marks / most)
    const middle = { x: (own.left + own.right) / 2, y: (own.top + own.bottom) / 2 }
    const smaller = {
      left: middle.x - (wide * scale) / 2,
      right: middle.x + (wide * scale) / 2,
      top: middle.y - (high * scale) / 2,
      bottom: middle.y + (high * scale) / 2,
    }
    const placed = marks === 0 ? { points: [], pitch } : place(marks, own, smaller)
    const labels: Shape[] = []
    if (tile.title !== '') {
      const text = cut(tile.title, own.right - own.left, measure)
      const top =
        layout === 'grid'
          ? middle.y - (frame.rows * pitch) / 2
          : placed.points.reduce((least, { y }) => Math.min(least, y), own.bottom) -
            placed.pitch / 2
      const y = Math.max(own.top, top) - 6
      labels.push(textAt(middle.x, y, text, theme.text, 'middle'))
    }
    let from = 0
    return tile.parts.map((part) => {
      const points = placed.points.slice(from, from + part.marks)
      from += part.marks
      return { part, tile, points, pitch: placed.pitch, labels }
    })
  })
}

/**
 * Places each part apart, in a round group or in a column, its name under it.
 *
 * @param units Drawings.
 * @param room Room.
 * @param setting Settings and texts.
 */
function placeApart({ tiles }: Units, room: Box, setting: Setting): Placed[] {
  const { options, theme, measure, format, spec, pixel } = setting
  const { field = '' } = spec.y[0] ?? {}
  const { layout, names } = options.unit
  const asked = given(options.unit.marksPerRow)
  const partsPerRow = given(options.unit.partsPerRow)
  const titled = tiles.some(({ title }) => title !== '')
  const title = titled ? TITLE : 0
  const rooms = split(tiles.length, room, title)
  const most = Math.max(1, ...tiles.flatMap(({ parts }) => parts.map(({ marks }) => marks)))
  const count = Math.max(1, ...tiles.map(({ parts }) => parts.length))
  const [first = room] = rooms
  const wide = first.right - first.left
  const under = names ? 2 * FONT_SIZE + 8 : 4
  const inColumns = layout === 'columns'
  /**
   * Largest marks with a number of parts side by side.
   */
  const sizeWith = (lanes: number) => {
    const rows = Math.ceil(count / lanes)
    const lane = wide / lanes
    const row = Math.max(1, (first.bottom - first.top - title) / rows)
    const high = Math.max(1, row - under)
    if (!inColumns) {
      const pitch = Math.min(lane * 0.92, high) / (2 * radiusOfGroup(most, 1))
      return { lanes, lane, row, high, pitch, width: 1 }
    }
    let [pitch, width] = [0, 1]
    for (let one = asked ?? 1; one <= (asked ?? most); one += 1) {
      const size = Math.min((lane * 0.8) / one, high / Math.ceil(most / one))
      if (size > pitch + 1e-9) [pitch, width] = [size, one]
    }
    if (pitch >= 3) pitch = gridOf(pixel).down(pitch)
    return { lanes, lane, row, high, pitch, width }
  }
  let best = sizeWith(Math.min(partsPerRow ?? count, count))
  if (partsPerRow === null && !inColumns) {
    for (let lanes = count - 1; lanes > 0; lanes -= 1) {
      const next = sizeWith(lanes)
      if (next.pitch > best.pitch * 1.05) best = next
    }
  }
  const { lanes, lane, row, high, pitch, width } = best
  const used = inColumns ? Math.ceil(most / width) * pitch : 2 * radiusOfGroup(most, pitch)
  return tiles.flatMap((tile, index) => {
    const own = rooms[index] as Box
    const heading: Shape[] = []
    if (tile.title !== '') {
      const text = cut(tile.title, wide, measure)
      const x = (own.left + own.right) / 2
      heading.push(textAt(x, own.top + FONT_SIZE, text, theme.text, 'middle'))
    }
    return tile.parts.map((part, place) => {
      const line = Math.floor(place / lanes)
      // The last line may hold fewer parts: they stand in the middle, but for columns.
      const parts = inColumns ? lanes : Math.min(lanes, tile.parts.length - line * lanes)
      const left = own.left + (wide - parts * lane) / 2
      const center = left + ((place % lanes) + 0.5) * lane
      const base = own.top + title + line * row + (high + used) / 2
      const points = inColumns
        ? Array.from({ length: part.marks }, (_, mark) => ({
            x: center + ((mark % width) - (width - 1) / 2) * pitch,
            y: base - (Math.floor(mark / width) + 0.5) * pitch,
          }))
        : inGroup(part.marks, { x: center, y: base - used / 2 }, pitch)
      const write = (text: string, down: number, color: string) =>
        textAt(center, base + down, cut(text, lane - 6, measure), color, 'middle')
      const labels = names
        ? [
            write(part.label, FONT_SIZE + 2, theme.text),
            write(format(part.value, field, 'label'), 2 * FONT_SIZE + 4, theme.muted),
          ]
        : []
      return { part, tile, points, pitch, labels: [...heading, ...labels] }
    })
  })
}

/**
 * What units must tell: the value of a mark, and what is left out.
 *
 * @param model Figures.
 * @param units Drawings.
 * @param setting Settings and texts.
 */
function notesOf(model: Model, { each, without }: Units, setting: Setting): Note[] {
  const { spec, format, describe } = setting
  const { field = '' } = spec.y[0] ?? {}
  const messages: ChartMessage[] = [
    ...model.notes.map(({ code, count }) => ({ code, values: { count } })),
    ...(without > 0 ? [{ code: 'value-missing', values: { count: without } }] : []),
  ]
  const mark =
    each === null || each === 1
      ? []
      : [{ code: 'unit-one-mark', values: { value: format(each, field, 'label') } }]
  const { together, partial } = notesOfDates([model.x[0], model.x.at(-1)], model.extent, setting)
  return [
    ...mark.map((message) => ({ text: describe(message), warning: false })),
    ...together,
    ...messages.map((message) => ({ text: describe(message), warning: true })),
    ...partial,
  ]
}
