/**
 * Reading of what is drawn as a list of boxes, a podium or a funnel: the arrows go along the
 * list, and a veil covers what is read.
 */

import type { TooltipContent } from './reading'
import type { Box } from './room'
import type { Setting } from './setting'
import type { Surface } from './surface'

/**
 * What stands in a box, where the pointer finds it.
 */
export interface Boxed {
  box: Box

  /**
   * Its drawing, beside which the tooltip stands. Default: the middle of the box.
   */
  mark?: Box
}

/**
 * Moves of the keyboard along a list.
 *
 * @param order Its places, in order.
 */
export function listMoves(order: readonly number[]): Surface['move'] {
  return (key, reading) => {
    const index = reading === null ? -1 : order.indexOf(reading.place)
    const moves: Record<string, number> = {
      ArrowUp: index - 1,
      ArrowLeft: index - 1,
      ArrowDown: index + 1,
      ArrowRight: index + 1,
      Home: 0,
      End: order.length - 1,
    }
    const next = moves[key]
    if (next === undefined) return null
    return { place: order[Math.max(0, Math.min(order.length - 1, next))] ?? 0, series: -1 }
  }
}

/**
 * Makes a list of boxes readable.
 *
 * @param list What is drawn.
 * @param order Its places, in the order of the keyboard.
 * @param contentOf What the tooltip says of one of them.
 * @param setting Colors.
 * @param orientation Way the list goes.
 */
export function boxSurface<T extends Boxed>(
  list: readonly T[],
  order: readonly number[],
  contentOf: (one: T) => TooltipContent,
  { theme }: Setting,
  orientation: Surface['orientation'] = 'vertical',
): Surface {
  const find = (x: number, y: number) => {
    const place = list.findIndex(
      ({ box }) => x >= box.left && x <= box.right && y >= box.top && y < box.bottom,
    )
    return place < 0 ? null : { place, series: -1 }
  }
  return {
    orientation,
    places: order,
    find,
    pick: find,
    beside({ place }) {
      const { box, mark } = list[place] ?? {}
      const { left = 0, right = 0, top = 0, bottom = 0 } = mark ?? box ?? {}
      const middle = { x: (left + right) / 2, y: (top + bottom) / 2 }
      return mark === undefined ? middle : { ...middle, box: mark }
    },
    move: listMoves(order),
    content({ place }) {
      const one = list[place]
      return one === undefined ? { title: '', rows: [], total: null, more: 0 } : contentOf(one)
    },
    guides({ place }) {
      const box = list[place]?.box
      if (box === undefined) return { under: [], over: [] }
      const { left, right, top, bottom } = box
      const room = { x: left, y: top, width: right - left, height: bottom - top, rx: 4 }
      const veil = { ...room, fill: theme.text, 'fill-opacity': 0.08 }
      return { under: [{ name: 'rect', attributes: veil }], over: [] }
    },
  }
}
