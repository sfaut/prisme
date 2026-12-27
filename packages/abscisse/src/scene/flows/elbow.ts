/**
 * Way of a flow: straight, a turn in the middle, then straight again. A flow is one thick stroke
 * along this middle line, and keeps its thickness in the turn; two edges drawn apart would come
 * closer there, and choke it.
 */

/**
 * A point of the drawing.
 */
export interface Point {
  x: number
  y: number
}

/**
 * Way of a flow.
 */
export interface Elbow {
  path: string

  /**
   * Points along it, close enough to find the flow under the pointer.
   */
  points: Point[]
}

/**
 * Points taken along a turn.
 */
const STEPS = 20

/**
 * Traces the way between two points.
 *
 * @param from Start.
 * @param to End, at its right.
 * @param width Thickness of the flow.
 * @param bend Share of the way taken by the turn: widened when it is too tight for the thickness,
 *     whose inner edge would fold.
 */
export function traceElbow(from: Point, to: Point, width: number, bend: number): Elbow {
  const whole = to.x - from.x
  const height = to.y - from.y
  if (Math.abs(height) < 0.01 || whole <= 0) {
    return { path: `M${write(from)}L${write(to)}`, points: [from, to] }
  }
  let turn = Math.max(1, whole * bend)
  while (turn < whole && tightest(turn, Math.abs(height)) < width / 2 + 2) turn += whole / 50
  turn = Math.min(turn, whole)
  const start = { x: from.x + (whole - turn) / 2, y: from.y }
  const end = { x: start.x + turn, y: to.y }
  const middle = (start.x + end.x) / 2
  const handles = `${write({ x: middle, y: from.y })} ${write({ x: middle, y: to.y })}`
  const along = Array.from({ length: STEPS + 1 }, (_, step) => {
    const [t, u] = [step / STEPS, 1 - step / STEPS]
    const inner = 3 * u * t
    return {
      x: u ** 3 * start.x + inner * middle + t ** 3 * end.x,
      y: start.y + (3 * u * t * t + t ** 3) * height,
    }
  })
  return {
    path: `M${write(from)}L${write(start)}C${handles} ${write(end)}L${write(to)}`,
    points: [from, ...along, to],
  }
}

/**
 * Smallest radius of a turn.
 *
 * @param length Its length.
 * @param height Its height.
 */
function tightest(length: number, height: number): number {
  let least = Infinity
  for (let step = 0; step <= STEPS; step += 1) {
    const [t, u] = [step / STEPS, 1 - step / STEPS]
    const [dx, dy] = [1.5 * length * (u * u + t * t), 6 * u * t * height]
    const [ddx, ddy] = [3 * length * (t - u), 6 * height * (u - t)]
    const curvature = Math.abs(dx * ddy - dy * ddx) / Math.hypot(dx, dy) ** 3
    if (curvature > 0) least = Math.min(least, 1 / curvature)
  }
  return least
}

/**
 * Distance between a point and a way.
 *
 * @param points Points of the way.
 * @param at Point.
 */
export function distanceTo(points: readonly Point[], at: Point): number {
  let nearest = Infinity
  for (let index = 1; index < points.length; index += 1) {
    const [a, b] = [points[index - 1] as Point, points[index] as Point]
    const [dx, dy] = [b.x - a.x, b.y - a.y]
    const length = dx * dx + dy * dy
    const share = length === 0 ? 0 : ((at.x - a.x) * dx + (at.y - a.y) * dy) / length
    const t = Math.max(0, Math.min(1, share))
    nearest = Math.min(nearest, Math.hypot(at.x - a.x - t * dx, at.y - a.y - t * dy))
  }
  return nearest
}

/**
 * Writes a point, to a hundredth of a pixel.
 *
 * @param point Point.
 */
function write({ x, y }: Point): string {
  return `${Math.round(x * 100) / 100},${Math.round(y * 100) / 100}`
}
