/**
 * Place and color of the slices: one ring per level, each slice under its parent, from the top and
 * clockwise. A slice of the first level has a color of its own, its children shades of it.
 */

import type { Value } from '../../contracts/data'
import { GRAYS } from '../../settings/colors'
import { nameOfValue, paint } from '../paint'
import type { Setting } from '../setting'
import { type Key, type Node, OTHERS, type PieModel, slicesOf } from './tree'

/**
 * Turn of the whole circle.
 */
export const TURN = 2 * Math.PI

/**
 * Arc under which a slice cannot be seen, in pixels: those it is made of are not drawn.
 */
const SEEN = 0.5

/**
 * Opacity of the shades: that of the first child, and that of the last one.
 */
const STRONGEST = 0.88
const LIGHTEST = 0.34

/**
 * Color of a slice: a shade lets the background through, in light as in dark.
 */
export interface Fill {
  color: string
  opacity: number
}

/**
 * A slice placed, its angles in radians from the top, clockwise.
 */
export interface Slice extends Fill {
  node: Node

  /**
   * From the first level to the slice itself.
   */
  path: Node[]
  start: number
  end: number

  /**
   * Its ring, 0 for the first one drawn, and the last ring it covers.
   */
  ring: number
  last: number

  /**
   * Place of its parent in the list, -1 in the first ring.
   */
  parent: number

  /**
   * Whether a click shows what it is made of.
   */
  opens: boolean
}

/**
 * The slice in the center, and the way to it.
 */
export interface Focus {
  node: Node

  /**
   * From the first level to the slice itself, empty for the whole pie.
   */
  path: Node[]
}

/**
 * Finds the slice zoomed on; one that is gone gives way to its parent.
 *
 * @param model Figures.
 * @param zoom Way to the slice.
 * @param setting Settings.
 */
export function focusOn(model: PieModel, zoom: readonly Key[], setting: Setting): Focus {
  const path: Node[] = []
  let node = model.root
  for (const key of zoom) {
    const next = childrenOf(node, setting).find((one) => one.key === key)
    if (next === undefined || next.children.length === 0) break
    path.push(next)
    node = next
  }
  return { node, path }
}

/**
 * The slices of a parent, as the settings gather them.
 *
 * @param node Parent.
 * @param setting Settings.
 */
function childrenOf(node: Node, { options }: Setting): Node[] {
  return slicesOf(node, options.pie.others, options.colors.length)
}

/**
 * Colors of the slices of the first level: the slices drawn take the first ones, in the order of
 * the data, so that two of them share none, then the slices gathered.
 *
 * @param model Figures.
 * @param setting Settings.
 */
export function colorsOf({ root }: PieModel, setting: Setting): (node: Node) => string {
  const drawn = new Set(childrenOf(root, setting))
  const byIndex = (a: Node, b: Node) => a.index - b.index
  const kept = root.children.filter((node) => drawn.has(node)).toSorted(byIndex)
  const gathered = root.children.filter((node) => !drawn.has(node)).toSorted(byIndex)
  const ranks = new Map([...kept, ...gathered].map((node, rank) => [node, rank]))
  return (node) => paint(setting.options, ranks.get(node) ?? 0, nameOfValue(node.key as Value))
}

/**
 * Number of rings to draw: the levels under a slice, as many as the settings show.
 *
 * @param node Slice in the center.
 * @param depth Rings shown, 0 for all.
 */
export function ringsOf(node: Node, depth: number): number {
  let count = 0
  let level = [node]
  while (level.length > 0 && (depth === 0 || count < depth)) {
    level = level.flatMap(({ children }) => children)
    if (level.length > 0) count += 1
  }
  return count
}

/**
 * Places the slices, ring after ring. One that has nothing under it, as those gathered, goes on to
 * the edge.
 *
 * @param focus Slice in the center.
 * @param rings Number of rings.
 * @param radius Radius of the pie.
 * @param colorOf Colors of the first level.
 * @param setting Settings.
 */
export function placeSlices(
  focus: Focus,
  rings: number,
  radius: number,
  colorOf: (node: Node) => string,
  setting: Setting,
): Slice[] {
  const slices: Slice[] = []
  const place = (parent: number, node: Node, path: Node[], ring: number, from: number): void => {
    let start = from
    const children = childrenOf(node, setting)
    const named = children.filter(({ key }) => key !== OTHERS).length
    children.forEach((child, rank) => {
      const end = start + (TURN * child.value) / focus.node.value
      const own = [...path, child]
      const seen = (end - start) * radius >= SEEN
      const inner = ring + 1 < rings && child.key !== OTHERS && child.children.length > 0 && seen
      slices.push({
        node: child,
        path: own,
        start,
        end,
        ring,
        last: inner ? ring : rings - 1,
        parent,
        opens: child.children.length > 0,
        ...fillOf(own, rank, named, colorOf),
      })
      start = end
    })
  }
  place(-1, focus.node, focus.path, 0, 0)
  // The list grows as it is read: a slice is followed by the ring of its children.
  for (let index = 0; index < slices.length; index += 1) {
    const { node, path, ring, start, last } = slices[index] as Slice
    if (last === ring && ring + 1 < rings) place(index, node, path, ring + 1, start)
  }
  return slices
}

/**
 * Color of a slice: a gray for those gathered, that of its first level, or a shade of it.
 *
 * @param path From the first level to the slice.
 * @param rank Its place beside the others of its parent.
 * @param count Number of them.
 * @param colorOf Colors of the first level.
 */
function fillOf(
  path: readonly Node[],
  rank: number,
  count: number,
  colorOf: (node: Node) => string,
): Fill {
  // The slices gathered are no level of the data: what they hold keeps its own color.
  const levels = path.filter(({ key }) => key !== OTHERS)
  const [first] = levels
  if (path.at(-1)?.key === OTHERS || first === undefined) {
    return { color: GRAYS[1], opacity: levels.length > 0 ? 0.7 : 1 }
  }
  if (levels.length === 1) return { color: colorOf(first), opacity: 1 }
  const strongest = STRONGEST - (levels.length - 2) * 0.08
  const step = count < 2 ? 0 : Math.min(0.24, (strongest - LIGHTEST) / (count - 1))
  return { color: colorOf(first), opacity: strongest - rank * step }
}
