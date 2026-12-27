/**
 * Arrangements of marks: a number of marks and a room give the place of each one, in the order the
 * parts follow one another. All the marks of a drawing have the same size.
 */

import { type Point, polar } from '../arc'
import type { Box } from '../room'
import type { UnitOptions } from '../../contracts/options'

/**
 * Marks placed, and their distance.
 */
export interface Places {
  points: Point[]
  pitch: number
}

/**
 * Way the parts follow one another, once settled.
 */
export type UnitFill = Exclude<NonNullable<UnitOptions['fill']>, 'auto'>

/**
 * Finds the greatest distance that leaves room for a number of marks.
 *
 * @param count Marks to place.
 * @param most Distance surely too great.
 * @param holds Number of marks that stand at a distance.
 */
function widest(count: number, most: number, holds: (pitch: number) => number): number {
  let [low, high] = [most / 1000, most]
  for (let step = 0; step < 40; step += 1) {
    const middle = (low + high) / 2
    if (holds(middle) >= count) low = middle
    else high = middle
  }
  return low
}

/**
 * Number of marks of a row that makes the greatest marks in a room.
 *
 * @param count Marks.
 * @param width Width of the room.
 * @param height Its height.
 */
export function columnsFor(count: number, width: number, height: number): number {
  let [best, size] = [1, 0]
  for (let columns = 1; columns <= count; columns += 1) {
    const pitch = Math.min(width / columns, height / Math.ceil(count / columns))
    if (pitch > size + 1e-9) [best, size] = [columns, pitch]
  }
  return best
}

/**
 * Rows of marks, in the middle of the room.
 *
 * @param count Marks.
 * @param room Room.
 * @param frame
 *     Marks of a row, and rows, of the greatest drawing: the others start from the same corner.
 * @param pitch Distance of the marks.
 * @param fill Way the marks follow one another.
 */
export function inGrid(
  count: number,
  room: Box,
  { columns, rows }: { columns: number; rows: number },
  pitch: number,
  fill: UnitFill,
): Places {
  const left = (room.left + room.right - columns * pitch) / 2 + pitch / 2
  const top = (room.top + room.bottom - rows * pitch) / 2 + pitch / 2
  const points = Array.from({ length: count }, (_, mark): Point => {
    if (fill === 'right') {
      return { x: left + Math.floor(mark / rows) * pitch, y: top + (mark % rows) * pitch }
    }
    const row = Math.floor(mark / columns)
    return {
      x: left + (mark % columns) * pitch,
      y: top + (fill === 'up' ? rows - 1 - row : row) * pitch,
    }
  })
  return { points, pitch }
}

/**
 * How seats stand around a center.
 */
export interface Seats {
  /**
   * Part of the circle, in degrees; an open one is centered on the top.
   */
  sweep: number

  /**
   * Radius of the hole, as a share of that of the whole.
   */
  hole: number

  /**
   * Number of rows, which wins over the hole; `null`, as many as needed.
   */
  rows: number | null

  /**
   * Turn, clockwise, in degrees.
   */
  rotation: number
  fill: UnitFill
}

/**
 * Number of seats of a row: two of them are never nearer than their distance, those of both ends of
 * an open row included.
 *
 * @param radius Radius of the row.
 * @param pitch Distance of the seats.
 * @param sweep Part of the circle, in degrees.
 */
function seatsOf(radius: number, pitch: number, sweep: number): number {
  if (radius < pitch / 2) return 1
  const step = (2 * Math.asin(pitch / (2 * radius)) * 180) / Math.PI
  const around = Math.floor(360 / step + 1e-9)
  return Math.max(1, sweep >= 360 ? around : Math.min(around, Math.floor(sweep / step + 1e-9) + 1))
}

/**
 * Room of a whole circle, for a radius of 1.
 */
const CIRCLE: Box = { left: -1, right: 1, top: -1, bottom: 1 }

/**
 * Seats around a center, in a circle or in a part of it. They are placed around a radius of 1, then
 * brought to the room, which their marks fill to its edges.
 *
 * @param count Marks.
 * @param room Room.
 * @param seats How they stand.
 */
export function inSeats(
  count: number,
  room: Box,
  { sweep, hole, rows: asked, rotation, fill }: Seats,
): Places {
  const closed = sweep >= 360
  const rowsAt = (pitch: number) => {
    const rows: { radius: number; seats: number }[] = []
    const inside = asked === null ? hole : 0
    for (let radius = 1 - pitch / 2; radius >= inside || rows.length === 0; radius -= pitch) {
      if (radius <= 0 || rows.length === asked) break
      rows.push({ radius, seats: seatsOf(radius, pitch, Math.min(sweep, 360)) })
    }
    return rows
  }
  const holds = (pitch: number) => rowsAt(pitch).reduce((all, { seats }) => all + seats, 0)
  const pitch = widest(count, 1.2, holds)
  const rows = rowsAt(pitch)
  // One seat fewer in the rows where they are the closest.
  for (let more = holds(pitch) - count; more > 0; more -= 1) {
    const tight = ({ radius, seats }: { radius: number; seats: number }) => seats / radius
    const row = rows
      .filter(({ seats }) => seats > 1)
      .reduce((a, b) => (tight(b) > tight(a) ? b : a))
    row.seats -= 1
  }
  const from = closed ? rotation : rotation - sweep / 2
  const seats = rows.flatMap(({ radius, seats: own }) =>
    Array.from({ length: own }, (_, seat) => {
      const share = closed ? (seat + 0.5) / own : own === 1 ? 0.5 : seat / (own - 1)
      return { share, radius, ...polar({ x: 0, y: 0 }, radius, from + share * sweep) }
    }),
  )
  if (fill === 'right') seats.sort((a, b) => a.share - b.share || b.radius - a.radius)
  // Rows come from the outside.
  if (fill === 'up') seats.sort((a, b) => a.radius - b.radius || a.share - b.share)
  const all = seats.map(({ x, y }) => ({ x, y }))
  // A whole circle keeps its center in the middle, wherever its seats fall.
  return fitIn(all, pitch, room, closed ? CIRCLE : undefined)
}

/**
 * Brings marks to a room, in its middle, as large as their edges allow.
 *
 * @param points Their places.
 * @param pitch Their distance.
 * @param room Room.
 * @param own What the marks cover; read in their places without it.
 */
function fitIn(points: readonly Point[], pitch: number, room: Box, own?: Box): Places {
  const xs = points.map(({ x }) => x)
  const ys = points.map(({ y }) => y)
  const { left, right, top, bottom } = own ?? {
    left: Math.min(...xs) - pitch / 2,
    right: Math.max(...xs) + pitch / 2,
    top: Math.min(...ys) - pitch / 2,
    bottom: Math.max(...ys) + pitch / 2,
  }
  const scale = Math.min(
    (room.right - room.left) / (right - left),
    (room.bottom - room.top) / (bottom - top),
  )
  const across = (room.left + room.right - (left + right) * scale) / 2
  const down = (room.top + room.bottom - (top + bottom) * scale) / 2
  return {
    points: points.map(({ x, y }) => ({ x: across + x * scale, y: down + y * scale })),
    pitch: pitch * scale,
  }
}

/**
 * Distance of the turns of a spiral, as a share of that of the marks.
 */
const SPIRAL = 0.6

/**
 * Radius of a group of marks in a spiral.
 *
 * @param count Marks.
 * @param pitch Their distance.
 */
export function radiusOfGroup(count: number, pitch: number): number {
  return pitch * (SPIRAL * Math.sqrt(count) + 0.5)
}

/**
 * A round group of marks, in a spiral from its middle.
 *
 * @param count Marks.
 * @param center Its middle.
 * @param pitch Distance of the marks.
 */
export function inGroup(count: number, center: Point, pitch: number): Point[] {
  const golden = Math.PI * (3 - Math.sqrt(5))
  return Array.from({ length: count }, (_, mark) => {
    const away = SPIRAL * pitch * Math.sqrt(mark + 0.5)
    const angle = mark * golden
    return { x: center.x + Math.cos(angle) * away, y: center.y + Math.sin(angle) * away }
  })
}

/**
 * A row of an outline: where it stands, and what it crosses.
 */
interface Span {
  y: number
  from: number
  to: number
  marks: number
}

/**
 * Marks inside an outline, row after row.
 *
 * @param count Marks.
 * @param lines Closed lines of the outline.
 * @param box Its box.
 * @param room Room.
 * @param fill Way the marks follow one another.
 * @param even Whether the marks keep one distance, rather than reaching both sides of a row.
 */
export function inOutline(
  count: number,
  lines: readonly (readonly Point[])[],
  box: readonly number[],
  room: Box,
  fill: UnitFill,
  even: boolean,
): Places {
  const [x = 0, y = 0, width = 100, height = 100] = box
  const [wide, high] = [room.right - room.left, room.bottom - room.top]
  const scale = Math.min(wide / width, high / height)
  const left = room.left + (wide - width * scale) / 2
  const top = room.top + (high - height * scale) / 2
  const drawn = lines.map((line) =>
    line.map((point) => ({ x: left + (point.x - x) * scale, y: top + (point.y - y) * scale })),
  )
  const heights = drawn.flatMap((line) => line.map((point) => point.y))
  const [first, last] = [Math.min(...heights), Math.max(...heights)]
  const rowsAt = (pitch: number): Span[] => {
    const rows = Math.max(1, Math.floor((last - first) / pitch))
    const start = (first + last - (rows - 1) * pitch) / 2
    return Array.from({ length: rows }, (_, row) => start + row * pitch).flatMap((at) =>
      crossed(drawn, at).map(([from, to]) => ({
        y: at,
        from,
        to,
        marks: Math.floor((to - from) / pitch + 0.15),
      })),
    )
  }
  const holds = (pitch: number) => rowsAt(pitch).reduce((all, { marks }) => all + marks, 0)
  const pitch = widest(count, Math.max(wide, high), holds)
  const spans = rowsAt(pitch).filter(({ marks }) => marks > 0)
  // The marks in excess leave the rows where they are the closest.
  for (let more = holds(pitch) - count; more > 0; more -= 1) {
    const tight = ({ from, to, marks }: Span) => marks / (to - from)
    const span = spans.reduce((a, b) => (tight(b) > tight(a) && b.marks > 0 ? b : a))
    span.marks -= 1
  }
  const points = spans.flatMap(({ y: at, from, to, marks }) => {
    const wide = even ? pitch : Math.min((to - from) / marks, pitch * 1.25)
    const step = marks > 1 ? wide : 0
    const start = (from + to - (marks - 1) * step) / 2
    return Array.from({ length: marks }, (_, mark) => ({ x: start + mark * step, y: at }))
  })
  if (fill === 'up') points.sort((a, b) => b.y - a.y || a.x - b.x)
  if (fill === 'right') points.sort((a, b) => a.x - b.x || a.y - b.y)
  return { points, pitch }
}

/**
 * What a row crosses inside closed lines: each pair of crossings bounds an inside, so that a line
 * within another one makes a hole.
 *
 * @param lines Closed lines.
 * @param at Height of the row.
 */
function crossed(lines: readonly (readonly Point[])[], at: number): [number, number][] {
  const found = lines.flatMap((line) =>
    line.flatMap((a, index) => {
      const b = line[(index + 1) % line.length] as Point
      if (a.y <= at === b.y <= at) return []
      return [a.x + ((at - a.y) / (b.y - a.y)) * (b.x - a.x)]
    }),
  )
  found.sort((a, b) => a - b)
  return Array.from({ length: Math.floor(found.length / 2) }, (_, pair) => [
    found[2 * pair] as number,
    found[2 * pair + 1] as number,
  ])
}
