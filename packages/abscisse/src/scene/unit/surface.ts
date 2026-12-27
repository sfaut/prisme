/**
 * Reading of units: the part whose mark is the nearest to the pointer; the others become lighter.
 */

import { listMoves } from '../boxes'
import type { Reading, Row } from '../reading'
import type { Box } from '../room'
import type { Setting } from '../setting'
import type { Scene } from '../shapes'
import type { DrawnPart } from './layout'

/**
 * How much of the other parts the veil hides.
 */
const VEIL = 0.7

/**
 * Makes units readable.
 *
 * @param parts Parts drawn.
 * @param room Room of the marks.
 * @param setting Settings and texts.
 */
export function unitSurface(
  parts: readonly DrawnPart[],
  room: Box,
  setting: Setting,
): NonNullable<Scene['own']> {
  const { spec, theme, format, describe } = setting
  const { field = '', label = field } = spec.y[0] ?? {}
  // A mark may go a little beyond the room: the veil covers every one whole.
  const edges = parts.flatMap(({ points, size }) =>
    points.map(({ x, y }) => ({ x, y, half: size / 2 + 1 })),
  )
  const [left, right, top, bottom] = edges.reduce(
    ([a, b, c, d], { x, y, half }) => [
      Math.min(a, x - half),
      Math.max(b, x + half),
      Math.min(c, y - half),
      Math.max(d, y + half),
    ],
    [room.left, room.right, room.top, room.bottom],
  )
  const whole = { x: left, y: top, width: right - left, height: bottom - top }
  const places = [...parts.keys()].filter((place) => (parts[place]?.points.length ?? 0) > 0)
  const find = (x: number, y: number): Reading | null => {
    let [nearest, distance] = [-1, Infinity]
    parts.forEach(({ points, size }, place) => {
      for (const point of points) {
        const away = Math.max(Math.abs(point.x - x), Math.abs(point.y - y))
        if (away < distance && away <= size * 0.75) [nearest, distance] = [place, away]
      }
    })
    return nearest < 0 ? null : { place: nearest, series: -1 }
  }
  return {
    pick: (place) => parts[place]?.picked ?? { x: null },
    surface: {
      orientation: 'horizontal',
      places,
      find,
      // What is left of the whole has no row.
      pick(x, y) {
        const found = find(x, y)
        return found === null || parts[found.place]?.rest === true ? null : found
      },
      beside({ place }) {
        const { points = [], size = 0 } = parts[place] ?? {}
        const xs = points.map(({ x }) => x)
        const ys = points.map(({ y }) => y)
        const box = {
          left: Math.min(...xs) - size / 2,
          right: Math.max(...xs) + size / 2,
          top: Math.min(...ys) - size / 2,
          bottom: Math.max(...ys) + size / 2,
        }
        return { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2, box }
      },
      move: listMoves(places),
      content({ place }) {
        const part = parts[place]
        if (part === undefined) return { title: '', rows: [], total: null, more: 0 }
        const { tile, label: name, color, value } = part
        const row = (text: string, figure: string, own = ''): Row => ({
          name: text,
          value: figure,
          color: own,
          share: '',
          pointed: false,
        })
        const share = tile.sum > 0 ? format((100 * value) / tile.sum, field, 'share') : '–'
        return {
          title: tile.title === '' ? name : `${tile.title}, ${name}`,
          rows: [
            row(label, format(value, field, 'tooltip'), color),
            row(describe({ code: 'share-of-total', values: {} }), share),
          ],
          total: null,
          more: 0,
        }
      },
      guides({ place }) {
        const veil = {
          ...whole,
          fill: theme.surface,
          'fill-opacity': VEIL,
        }
        const shapes = parts[place]?.shapes.filter(({ name }) => name !== 'mask') ?? []
        const labels = parts[place]?.labels ?? []
        return { under: [], over: [{ name: 'rect', attributes: veil }, ...shapes, ...labels] }
      },
    },
  }
}
