/**
 * Click on a mark: the point nearest to the pointer, when it is near enough.
 */

import type { Scene, Spot } from '../scene/shapes'

/**
 * Farthest distance of a click from its point, in pixels: a finger is wide.
 */
const REACH = 24

/**
 * The point of a drawing under the pointer, `null` when none is near.
 *
 * @param scene Drawing.
 * @param svg Its element.
 * @param event Click.
 */
export function spotAt(scene: Scene, svg: Element, event: MouseEvent): Spot | null {
  const box = svg.getBoundingClientRect()
  // The page can show the drawing at another size than its own.
  const ratio = box.width > 0 ? scene.width / box.width : 1
  const x = (event.clientX - box.left) * ratio
  const y = (event.clientY - box.top) * ratio
  let nearest: Spot | null = null
  let distance = REACH
  for (const spot of scene.spots) {
    const away = Math.hypot(spot.x - x, spot.y - y)
    if (away <= distance) [nearest, distance] = [spot, away]
  }
  return nearest
}
