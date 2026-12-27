/**
 * Labels over the slices: flat, else along the ring, else along the radius. One that would go over
 * the edge of its slice is left to the tooltip.
 */

import { textColorOn } from '../ink'
import type { Setting } from '../setting'
import { FONT_SIZE, type Shape, textAt, withHalo } from '../shapes'
import { type Slice, TURN } from './slices'

/**
 * Slice of a ring where a text is written.
 */
export interface Sector {
  x: number
  y: number
  inner: number
  outer: number
  start: number
  end: number
}

/**
 * Height of a text and room around it, in pixels.
 */
const TALL = FONT_SIZE
const AROUND = 3

/**
 * Writes the first text that its slice can hold, `null` when it holds none.
 *
 * @param slice Slice.
 * @param sector Its place.
 * @param texts Texts, the most complete first.
 * @param setting Colors and texts.
 */
export function drawInside(
  { color, opacity }: Slice,
  sector: Sector,
  texts: readonly string[],
  { measure, theme, ink = textColorOn }: Setting,
): Shape | null {
  const middle = (sector.start + sector.end) / 2
  // From a point, a slice is wider toward its edge.
  const at = sector.inner + (sector.outer - sector.inner) * (sector.inner > 0 ? 0.5 : 0.62)
  const x = sector.x + Math.sin(middle) * at
  const y = sector.y - Math.cos(middle) * at
  for (const text of texts) {
    const width = measure(text)
    const turn = [0, middle, middle - Math.PI / 2].map(upright).find((angle) => {
      return isWithin(x, y, width / 2 + AROUND, TALL / 2 + AROUND, angle, sector)
    })
    if (text === '' || turn === undefined) continue
    const over = ink(color, opacity)
    const flat = textAt(x, y + FONT_SIZE / 3, text, over ?? theme.text, 'middle')
    const degrees = Math.round((turn * 3600) / Math.PI / 2) / 10
    const attributes = {
      ...flat.attributes,
      'pointer-events': 'none',
      ...(degrees === 0
        ? {}
        : { transform: `rotate(${degrees} ${Math.round(x * 100) / 100} ${y.toFixed(2)})` }),
    }
    const shape = { ...flat, attributes }
    return over === null ? withHalo(shape, theme) : shape
  }
  return null
}

/**
 * The same direction, for a text that is never upside down.
 *
 * @param angle Angle, in radians.
 */
function upright(angle: number): number {
  const turned = Math.atan2(Math.sin(angle), Math.cos(angle))
  if (turned > Math.PI / 2 + 1e-9) return turned - Math.PI
  return turned < -Math.PI / 2 - 1e-9 ? turned + Math.PI : turned
}

/**
 * Whether a box around a point stays in a slice, told at its corners and along its sides.
 *
 * @param x Middle of the box.
 * @param y Middle of the box.
 * @param wide Half of its width.
 * @param tall Half of its height.
 * @param turn Its angle.
 * @param sector Slice.
 */
function isWithin(
  x: number,
  y: number,
  wide: number,
  tall: number,
  turn: number,
  sector: Sector,
): boolean {
  const steps = [-1, -0.5, 0, 0.5, 1]
  const points = steps.flatMap((step) => [
    [step * wide, tall],
    [step * wide, -tall],
    [wide, step * tall],
    [-wide, step * tall],
  ])
  const whole = sector.end - sector.start > TURN - 1e-6
  return points.every(([along = 0, across = 0]) => {
    const right = x + along * Math.cos(turn) - across * Math.sin(turn) - sector.x
    const down = y + along * Math.sin(turn) + across * Math.cos(turn) - sector.y
    const { angle, distance } = polarOf(right, down)
    if (distance < sector.inner || distance > sector.outer) return false
    return whole || (angle >= sector.start && angle <= sector.end)
  })
}

/**
 * Angle of a point from the top, clockwise, and its distance to the center.
 *
 * @param right Position from the center.
 * @param down Position from the center.
 */
export function polarOf(right: number, down: number): { angle: number; distance: number } {
  return { angle: (Math.atan2(right, -down) + TURN) % TURN, distance: Math.hypot(right, down) }
}
