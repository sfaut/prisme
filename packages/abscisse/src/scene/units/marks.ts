/**
 * Drawing of the marks of a part: circles and squares as one path, an outline once per mark, an
 * image as it is or filled with the color of the part.
 */

import type { CompleteOptions } from '../../settings/schema'
import type { Point } from '../arc'
import type { Shape } from '../shapes'
import { linesOf, outlineOf } from './outline'

const round = (value: number) => Math.round(value * 100) / 100

/**
 * Draws marks.
 *
 * @param points Their places.
 * @param size Side of a mark.
 * @param color Color of the part.
 * @param mark Mark.
 * @param id Name of the mask of an image, unique in the page.
 */
export function drawMarks(
  points: readonly Point[],
  size: number,
  color: string,
  mark: CompleteOptions['unit']['shape'],
  id: string,
): Shape[] {
  if (points.length === 0) return []
  const half = size / 2
  if (mark === 'circle') {
    const r = round(half)
    const d = points
      .map(
        ({ x, y }) =>
          `M${round(x - half)},${round(y)}a${r},${r} 0 1 1 ${2 * r},0a${r},${r} 0 1 1 ${-2 * r},0Z`,
      )
      .join('')
    return [{ name: 'path', attributes: { d, fill: color } }]
  }
  if (mark === 'square') {
    const side = round(size)
    const d = points
      .map(({ x, y }) => `M${round(x - half)},${round(y - half)}h${side}v${side}h${-side}Z`)
      .join('')
    return [{ name: 'path', attributes: { d, fill: color } }]
  }
  if (typeof mark === 'object' && 'image' in mark) {
    const images = points.map(({ x, y }): Shape => {
      const place = { x: x - half, y: y - half, width: size, height: size }
      return { name: 'image', attributes: { href: mark.image, ...place } }
    })
    if (mark.tinted === false) return images
    // The image cuts the color: only its shape is kept.
    const xs = points.map(({ x }) => x)
    const ys = points.map(({ y }) => y)
    const [left, top] = [Math.min(...xs) - half, Math.min(...ys) - half]
    const box = {
      x: left,
      y: top,
      width: Math.max(...xs) + half - left,
      height: Math.max(...ys) + half - top,
    }
    const units = { maskUnits: 'userSpaceOnUse', 'mask-type': 'alpha' }
    return [
      { name: 'mask', attributes: { id, ...units, ...box }, children: images },
      { name: 'rect', attributes: { ...box, fill: color, mask: `url(#${id})` } },
    ]
  }
  const { path, viewBox } = outlineOf(mark)
  // Read for its mistakes: a path that cannot be read would draw nothing, without a word.
  linesOf(path)
  const [x0 = 0, y0 = 0, width = 100, height = 100] = viewBox
  const scale = size / Math.max(width, height)
  const children = points.map(({ x, y }): Shape => {
    const [left, top] = [x - (width * scale) / 2, y - (height * scale) / 2]
    const transform = `translate(${round(left)} ${round(top)}) scale(${scale.toFixed(4)}) translate(${-x0} ${-y0})`
    return { name: 'path', attributes: { d: path, transform } }
  })
  return [{ name: 'g', attributes: { fill: color, 'fill-rule': 'evenodd' }, children }]
}
