/**
 * Outlines: those that the library knows, drawn for it, and the reading of the path of any other
 * one. An outline serves twice: as a mark, and as the shape that the marks fill.
 */

import type { ShapeName, CustomShape } from '../../contracts/options'
import { ChartError } from '../../messages'
import type { Point } from '../arc'

/**
 * Outlines, in a box of 100 by 100.
 */
export const OUTLINES: Record<ShapeName, string> = {
  triangle: 'M50 6L97 92L3 92Z',
  diamond: 'M50 2L98 50L50 98L2 50Z',
  hexagon: 'M50 2L92 26L92 74L50 98L8 74L8 26Z',
  star: 'M50.0 5.0L61.8 36.8L95.7 38.2L69.0 59.2L78.2 91.8L50.0 73.0L21.8 91.8L31.0 59.2L4.3 38.2L38.2 36.8Z',
  heart:
    'M50 93C18 67 4 51 4 32C4 16 16 7 28 7C38 7 46 13 50 22C54 13 62 7 72 7C84 7 96 16 96 32C96 51 82 67 50 93Z',
  drop: 'M50 3C62 24 84 44 84 65A34 32 0 0 1 16 65C16 44 38 24 50 3Z',
  house: 'M50 6L97 47L85 47L85 94L15 94L15 47L3 47Z',
  person:
    'M50 3A13 13 0 0 1 50 29A13 13 0 0 1 50 3ZM34 34L66 34Q76 34 76 44L76 67L67 67L67 97L53 97L53 70L47 70L47 97L33 97L33 67L24 67L24 44Q24 34 34 34Z',
  tree: 'M50 3L78 38L67 38L87 62L72 62L95 85L57 85L57 97L43 97L43 85L5 85L28 62L13 62L33 38L22 38Z',
  bolt: 'M60 3L18 56L45 56L36 97L82 40L54 40Z',
}

/**
 * Path of a funnel, wide at the top.
 *
 * @param neck Width of its tube, as a share of its own.
 * @param tube Height of its tube, as a share of its own.
 */
export function funnelOf(neck: number, tube: number): string {
  const [left, right, from] = [50 - 48 * neck, 50 + 48 * neck, 96 - 92 * tube]
  const foot = tube > 0 ? `L${right} 96L${left} 96` : ''
  return `M2 4L98 4L${right} ${from}${foot}L${left} ${from}Z`
}

/**
 * Turns closed lines, and gives the box that holds them.
 *
 * @param lines Closed lines.
 * @param box Their box.
 * @param turn Turn, clockwise, in degrees.
 */
export function turned(
  lines: Point[][],
  box: readonly number[],
  turn: number,
): { lines: Point[][]; box: readonly number[] } {
  if (turn % 360 === 0) return { lines, box }
  const angle = (turn * Math.PI) / 180
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)]
  const moved = lines.map((line) =>
    line.map(({ x, y }) => ({ x: x * cos - y * sin, y: x * sin + y * cos })),
  )
  const xs = moved.flatMap((line) => line.map(({ x }) => x))
  const ys = moved.flatMap((line) => line.map(({ y }) => y))
  const [left, top] = [Math.min(...xs), Math.min(...ys)]
  return { lines: moved, box: [left, top, Math.max(...xs) - left, Math.max(...ys) - top] }
}

/**
 * Path and box of an outline.
 *
 * @param outline Name, or outline of one's own.
 */
export function outlineOf(outline: ShapeName | CustomShape): Required<CustomShape> {
  if (typeof outline === 'string') return { path: OUTLINES[outline], viewBox: [0, 0, 100, 100] }
  return { path: outline.path, viewBox: outline.viewBox ?? [0, 0, 100, 100] }
}

/**
 * Number of points of a curve.
 */
const STEPS = 12

/**
 * Numbers that each command of a path takes.
 */
const TAKES: Record<string, number> = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7, Z: 0 }

/**
 * Turns a path into the points of its closed lines, its curves cut into short segments.
 *
 * @param path The `d` of a path.
 * @throws ChartError When it cannot be read.
 */
export function linesOf(path: string): Point[][] {
  const wrong = () => new ChartError('shape-path', { path: path.slice(0, 40) })
  if (/[^MLHVCSQTAZmlhvcsqtaz\d\s,.+eE-]/.test(path) || !/^\s*[Mm]/.test(path)) throw wrong()
  const lines: Point[][] = []
  let at: Point = { x: 0, y: 0 }
  let start = at
  let handle: { point: Point; of: string } | null = null
  const add = (point: Point) => {
    lines.at(-1)?.push(point)
    at = point
  }
  for (const [, letter = '', rest = ''] of path.matchAll(/([a-zA-Z])([^a-df-zA-DF-Z]*)/g)) {
    const numbers = numbersIn(rest, letter)
    const command = letter.toUpperCase()
    const count = TAKES[command]
    if (count === undefined || (count === 0 ? numbers.length > 0 : numbers.length % count !== 0)) {
      throw wrong()
    }
    if (count > 0 && numbers.length === 0) throw wrong()
    if (command === 'Z') {
      at = start
      handle = null
      continue
    }
    for (let index = 0; index < numbers.length; index += count) {
      const own = numbers.slice(index, index + count)
      const from = at
      const point = (place: number): Point => ({
        x: (own[place] as number) + (letter === command ? 0 : from.x),
        y: (own[place + 1] as number) + (letter === command ? 0 : from.y),
      })
      // What follows the first point of a move are lines.
      if (command === 'M' && index === 0) {
        at = start = point(0)
        lines.push([at])
      } else if (command === 'M' || command === 'L') add(point(0))
      else if (command === 'H')
        add({ x: (own[0] as number) + (letter === 'H' ? 0 : from.x), y: from.y })
      else if (command === 'V')
        add({ x: from.x, y: (own[0] as number) + (letter === 'V' ? 0 : from.y) })
      else if (command === 'A') arc(from, own, point(5)).forEach(add)
      else {
        const smooth = command === 'S' || command === 'T'
        const same: boolean = handle !== null && (command === 'S' ? 'CS' : 'QT').includes(handle.of)
        const turned: Point =
          same && handle !== null
            ? { x: 2 * from.x - handle.point.x, y: 2 * from.y - handle.point.y }
            : from
        const given = Array.from({ length: count / 2 }, (_, place) => point(2 * place))
        const points: Point[] = [from, ...(smooth ? [turned] : []), ...given]
        for (let step = 1; step <= STEPS; step += 1) add(curve(points, step / STEPS))
        handle = { point: points.at(-2) as Point, of: command }
        continue
      }
      handle = null
    }
  }
  const closed = lines.filter((line) => line.length > 2)
  if (closed.length === 0) throw wrong()
  return closed
}

/**
 * Reads the numbers of a command. The two flags of an arc may be stuck to what follows them.
 *
 * @param text Text after its letter.
 * @param letter Its letter.
 */
function numbersIn(text: string, letter: string): number[] {
  const number = /\s*,?\s*([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)/y
  const flag = /\s*,?\s*([01])/y
  const numbers: number[] = []
  let index = 0
  while (index < text.length) {
    const place = numbers.length % 7
    const form = letter.toUpperCase() === 'A' && (place === 3 || place === 4) ? flag : number
    form.lastIndex = index
    const found = form.exec(text)
    if (found === null) return /^[\s,]*$/.test(text.slice(index)) ? numbers : [NaN, NaN, NaN]
    numbers.push(Number(found[1]))
    index = form.lastIndex
  }
  return numbers
}

/**
 * A point of a curve, from its handles.
 *
 * @param points Start, handles and end.
 * @param share How far along the curve.
 */
function curve(points: readonly Point[], share: number): Point {
  let level = [...points]
  while (level.length > 1) {
    level = level.slice(1).map((next, index) => {
      const { x, y } = level[index] as Point
      return { x: x + (next.x - x) * share, y: y + (next.y - y) * share }
    })
  }
  return level[0] as Point
}

/**
 * Points of an arc of an ellipse, as SVG writes it
 * (https://www.w3.org/TR/SVG11/implnote.html#ArcImplementationNotes).
 *
 * @param from Start.
 * @param numbers Radii, rotation and flags.
 * @param to End.
 */
function arc(from: Point, numbers: readonly number[], to: Point): Point[] {
  const [a = 0, b = 0, turn = 0, large = 0, way = 0] = numbers
  if (a === 0 || b === 0 || (from.x === to.x && from.y === to.y)) return [to]
  const angle = (turn * Math.PI) / 180
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)]
  const [dx, dy] = [(from.x - to.x) / 2, (from.y - to.y) / 2]
  const [x, y] = [cos * dx + sin * dy, cos * dy - sin * dx]
  const least = Math.sqrt((x / a) ** 2 + (y / b) ** 2)
  const [rx, ry] = [Math.abs(a) * Math.max(1, least), Math.abs(b) * Math.max(1, least)]
  const over = Math.max(0, (rx * ry) ** 2 - (rx * y) ** 2 - (ry * x) ** 2)
  const share = Math.sqrt(over / ((rx * y) ** 2 + (ry * x) ** 2)) * (large === way ? -1 : 1)
  const [cx, cy] = [(share * rx * y) / ry, (-share * ry * x) / rx]
  const first = Math.atan2((y - cy) / ry, (x - cx) / rx)
  const last = Math.atan2((-y - cy) / ry, (-x - cx) / rx)
  let sweep = last - first
  if (way === 1 && sweep < 0) sweep += 2 * Math.PI
  if (way === 0 && sweep > 0) sweep -= 2 * Math.PI
  const count = 2 * STEPS
  return Array.from({ length: count }, (_, step) => {
    if (step === count - 1) return to
    const at = first + (sweep * (step + 1)) / count
    const [u, v] = [cx + rx * Math.cos(at), cy + ry * Math.sin(at)]
    return {
      x: cos * u - sin * v + (from.x + to.x) / 2,
      y: sin * u + cos * v + (from.y + to.y) / 2,
    }
  })
}
