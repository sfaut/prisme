/**
 * Arcs around a center: angles in degrees, 0 at the top and clockwise.
 */

/**
 * A position in the drawing.
 */
export interface Point {
  x: number
  y: number
}

/**
 * Position at an angle and a distance.
 *
 * @param center Center.
 * @param radius Distance.
 * @param angle Angle.
 */
export function polar(center: Point, radius: number, angle: number): Point {
  const turn = (angle * Math.PI) / 180
  return { x: center.x + Math.sin(turn) * radius, y: center.y - Math.cos(turn) * radius }
}

/**
 * Trace of an arc. A whole circle is drawn in two halves, which SVG would otherwise leave out.
 *
 * @param center Center.
 * @param radius Radius.
 * @param from First angle.
 * @param to Last angle, after the first one.
 */
export function traceArc(center: Point, radius: number, from: number, to: number): string {
  const write = ({ x, y }: Point) => `${round(x)},${round(y)}`
  const steps = to - from > 180 ? [(from + to) / 2, to] : [to]
  return [
    `M${write(polar(center, radius, from))}`,
    ...steps.map(
      (angle) => `A${round(radius)},${round(radius)} 0 0 1 ${write(polar(center, radius, angle))}`,
    ),
  ].join('')
}

const round = (value: number) => Math.round(value * 100) / 100

/**
 * Sides of what an arc covers around a center at 0, for a radius of 1, the center included.
 *
 * @param from First angle.
 * @param to Last angle.
 */
export function extentOfArc(from: number, to: number) {
  const sides = { left: 0, right: 0, top: 0, bottom: 0 }
  const angles = [from, to]
  for (let angle = Math.ceil(from / 90) * 90; angle <= to; angle += 90) angles.push(angle)
  for (const angle of angles) {
    const { x, y } = polar({ x: 0, y: 0 }, 1, angle)
    sides.left = Math.min(sides.left, x)
    sides.right = Math.max(sides.right, x)
    sides.top = Math.min(sides.top, y)
    sides.bottom = Math.max(sides.bottom, y)
  }
  return sides
}
