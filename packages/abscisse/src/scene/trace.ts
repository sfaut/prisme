/**
 * Traces of the lines and of the areas. D3 gives the curve; where a part of it is drawn otherwise,
 * or lies beyond the bounds of an axis, the curve is turned into short straight pieces and cut by
 * computation: a mask would need a name unique in the page, and would hide what is drawn wrong.
 */

import { area, type CurveFactory, curveLinear, curveMonotoneX, curveStep, line } from 'd3-shape'

import type { CompleteOptions } from '../settings/schema'
import type { Frame } from './axes'

/**
 * A position.
 */
export type Position = readonly [x: number, y: number]

/**
 * A point of a series: its height, and that where its area starts.
 */
export interface Mark {
  x: number
  y: number
  base: number
}

const CURVES: Record<CompleteOptions['line']['curve'], CurveFactory> = {
  straight: curveLinear,
  smooth: curveMonotoneX,
  step: curveStep,
}

/**
 * Pieces of a turn once made straight: a quarter of a pixel away from the curve at most, at the
 * sizes of a chart.
 */
const PIECES = 16

/**
 * What a position, a sum of fractions, may lie beyond the edge where it stands, in pixels.
 */
export const HAIR = 0.01

/**
 * Digits kept in a trace, more than a screen shows.
 */
const DIGITS = 2

/**
 * A curve, by its name.
 */
export type Curve = keyof typeof CURVES

/**
 * Trace of a line, whole.
 *
 * @param marks Points.
 * @param curve Its curve.
 */
export function traceLine(marks: readonly Mark[], curve: Curve): string {
  const make = line<Mark>(
    (mark) => mark.x,
    (mark) => mark.y,
  )
  return make.curve(CURVES[curve]).digits(DIGITS)([...marks]) ?? ''
}

/**
 * Trace of an area, whole.
 *
 * @param marks Points.
 * @param curve Its curve.
 */
export function traceArea(marks: readonly Mark[], curve: Curve): string {
  const make = area<Mark>(
    (mark) => mark.x,
    (mark) => mark.base,
    (mark) => mark.y,
  )
  return make.curve(CURVES[curve]).digits(DIGITS)([...marks]) ?? ''
}

/**
 * Turns a curve into straight pieces.
 *
 * @param points Points of the curve.
 * @param curve Its curve.
 */
export function flatten(points: readonly Position[], curve: Curve): Position[] {
  const flat: Position[] = []
  const add = (x: number, y: number) => void flat.push([x, y])
  const pen = {
    moveTo: add,
    lineTo: add,
    closePath: () => {},
    bezierCurveTo(ax: number, ay: number, bx: number, by: number, x: number, y: number) {
      const [x0, y0] = flat.at(-1) as Position
      for (let piece = 1; piece <= PIECES; piece += 1) {
        const t = piece / PIECES
        const u = 1 - t
        const mix = (a: number, b: number, c: number, d: number) =>
          u ** 3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t ** 3 * d
        add(mix(x0, ax, bx, x), mix(y0, ay, by, y))
      }
    },
  }
  const make = line<Position>().curve(CURVES[curve])
  make.context(pen as unknown as CanvasRenderingContext2D)([...points])
  return flat
}

/**
 * Point of a segment at a value of one of its axes.
 *
 * @param a Start of the segment.
 * @param b Its end.
 * @param axis 0 for X, 1 for Y.
 * @param value Value on that axis.
 */
function crossing(a: Position, b: Position, axis: 0 | 1, value: number): Position {
  const t = (value - a[axis]) / (b[axis] - a[axis])
  const other = axis === 0 ? 1 : 0
  const at = a[other] + t * (b[other] - a[other])
  return axis === 0 ? [value, at] : [at, value]
}

/**
 * Keeps what a line has between two bounds of an axis, in as many lines as needed.
 *
 * @param points Points of the line, straight between them.
 * @param axis 0 for X, 1 for Y.
 * @param from Lowest value kept.
 * @param to Highest value kept.
 */
export function crop(
  points: readonly Position[],
  axis: 0 | 1,
  from: number,
  to: number,
): Position[][] {
  const parts: Position[][] = []
  let part: Position[] = []
  const close = () => {
    if (part.length > 1) parts.push(part)
    part = []
  }
  points.forEach((point, index) => {
    const before = points[index - 1]
    const within = point[axis] >= from && point[axis] <= to
    if (before === undefined) {
      if (within) part.push(point)
      return
    }
    const forward = point[axis] >= before[axis]
    // The bounds crossed on the way, in the order they are met.
    const bounds = (forward ? [from, to] : [to, from]).filter(
      (bound) => (before[axis] - bound) * (point[axis] - bound) < 0,
    )
    for (const bound of bounds) {
      const enters = forward ? bound === from : bound === to
      part.push(crossing(before, point, axis, bound))
      if (!enters) close()
    }
    if (within) part.push(point)
    else close()
  })
  close()
  return parts
}

/**
 * Brings what a line has beyond the bounds of Y back onto them: the edge of an area.
 *
 * @param points Points of the line, straight between them.
 * @param top Highest position.
 * @param bottom Lowest position.
 */
function flattenEdge(points: readonly Position[], top: number, bottom: number): Position[] {
  return points.flatMap((point, index) => {
    const before = points[index - 1]
    const met =
      before === undefined
        ? []
        : (point[1] >= before[1] ? [top, bottom] : [bottom, top])
            .filter((bound) => (before[1] - bound) * (point[1] - bound) < 0)
            .map((bound) => crossing(before, point, 1, bound))
    return [...met, [point[0], Math.min(bottom, Math.max(top, point[1]))] as const]
  })
}

/**
 * Trace of straight pieces.
 *
 * @param points Points.
 */
function traceOf(points: readonly Position[]): string {
  return line<Position>().digits(DIGITS)([...points]) ?? ''
}

/**
 * Trace of what a line has within a room.
 *
 * @param points Points of the line, straight between them.
 * @param frame Room.
 */
export function traceWithin(points: readonly Position[], frame: Frame): string {
  return crop(snap(points, frame), 0, frame.left, frame.right)
    .flatMap((part) => crop(part, 1, frame.top, frame.bottom))
    .map(traceOf)
    .join('')
}

/**
 * Puts on the edge the points that lie beyond it by a hair, which would be cut.
 *
 * @param points Points.
 * @param frame Room.
 */
function snap(points: readonly Position[], frame: Frame): Position[] {
  const near = (value: number, edges: readonly number[]) =>
    edges.find((edge) => Math.abs(value - edge) < HAIR) ?? value
  const { left, right, top, bottom } = frame
  return points.map(([x, y]) => [near(x, [left, right]), near(y, [top, bottom])])
}

/**
 * Trace of what an area has within a room.
 *
 * @param marks Points.
 * @param curve Its curve.
 * @param frame Room.
 */
export function traceAreaWithin(marks: readonly Mark[], curve: Curve, frame: Frame): string {
  const edge = (points: Position[]) => {
    const [part = []] = crop(snap(flatten(points, curve), frame), 0, frame.left, frame.right)
    return flattenEdge(part, frame.top, frame.bottom)
  }
  const upper = edge(marks.map(({ x, y }) => [x, y]))
  const lower = edge(marks.map(({ x, base }) => [x, base]))
  return upper.length === 0 ? '' : `${traceOf([...upper, ...lower.toReversed()])}Z`
}
