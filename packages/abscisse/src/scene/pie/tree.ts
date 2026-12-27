/**
 * The figures of a pie: a tree whose first level is X, then the levels after it. A slice is as
 * large as its rows together. The smallest ones are gathered at each drawing, as the settings ask.
 */

import { limitOf } from '../../settings/words'
import type { ChartTable, Value } from '../../contracts/data'
import type { PieOptions } from '../../contracts/options'
import type { ChartSpec, Dimension } from '../../contracts/spec'
import { readNumbers } from '../../data/values'
import { ChartError } from '../../messages'
import { nameOfValue } from '../paint'

/**
 * Stands for the slices gathered, where a slice has its value of the data.
 */
export const OTHERS = Symbol('others')

/**
 * What tells a slice from those beside it.
 */
export type Key = Value | typeof OTHERS

/**
 * A slice, and those it is made of.
 */
export interface Node {
  key: Key

  /**
   * Column of its value, for the text of it.
   */
  dimension: Dimension | undefined
  value: number
  children: Node[]

  /**
   * Place among the slices of its parent, in the data.
   */
  index: number
}

/**
 * What a pie draws, ready to be placed.
 */
export interface PieModel {
  root: Node

  /**
   * Figure drawn: its name, its column, and how it was computed.
   */
  measure: { name: string; field: string; compute: string | undefined }

  /**
   * First and last values of X in the answer, in its order.
   */
  ends: [Value, Value]

  /**
   * First and last dates of the data, `null` when X does not group dates.
   */
  extent: ChartTable['extent'] | null

  /**
   * What the drawing must tell.
   */
  notes: NonNullable<ChartTable['notes']>
}

/**
 * Prepares a table whose groups are the levels, from the center outwards. A missing figure and a
 * zero have no slice.
 *
 * @param table Answer of the source, checked.
 * @param spec What to draw.
 * @throws ChartError When a slice has several values, or a negative one.
 */
export function treeOf(table: ChartTable, spec: ChartSpec): PieModel {
  const levels = [spec.x, ...(spec.levels ?? [])]
  const groups = table.columns.slice(0, levels.length)
  const [column] = table.columns.slice(-1)
  const figures = readNumbers(column?.values ?? [], column?.name ?? '')
  const root: Node = { key: null, dimension: undefined, value: 0, children: [], index: 0 }
  const known = new Map<Node, Map<Value, Node>>()
  const counts = new Map<Node, number>()

  figures.forEach((figure, row) => {
    const path = groups.map(({ values }) => values[row] ?? null)
    const names = () => path.map((one) => one ?? '—').join(', ')
    if ((figure ?? 0) < 0) throw new ChartError('pie-negative', { name: names() })
    let node = root
    for (const [level, key] of path.entries()) {
      const own = known.get(node) ?? new Map<Value, Node>()
      known.set(node, own)
      let child = own.get(key)
      if (child === undefined) {
        child = { key, dimension: levels[level], value: 0, children: [], index: own.size }
        own.set(key, child)
        node.children.push(child)
      }
      node = child
    }
    const count = (counts.get(node) ?? 0) + 1
    if (count > 1) {
      const all = path.map(String).join(', ')
      throw new ChartError('point-twice', { count, point: `"${all}"` })
    }
    counts.set(node, count)
    node.value = figure ?? 0
  })

  const { values = [], type } = table.columns[0] ?? {}
  const sort = spec.sort ?? (type === 'text' ? 'value' : 'data')
  settle(root, sort === 'value')
  const { seriesOrder = [] } = spec
  const rank = ({ key }: Node) =>
    seriesOrder.includes(nameOfValue(key as Value))
      ? seriesOrder.indexOf(nameOfValue(key as Value))
      : seriesOrder.length
  root.children.sort((a, b) => rank(a) - rank(b))
  const [{ field = '', compute } = {}] = spec.y
  return {
    root,
    measure: { name: column?.name ?? '', field, compute },
    ends: [values[0] ?? null, values.at(-1) ?? null],
    extent: table.extent ?? null,
    notes: table.notes ?? [],
  }
}

/**
 * Adds the slices up from the outermost ones, leaves the empty ones out, and orders them.
 *
 * @param node Slice.
 * @param greatest Whether the greatest comes first, in place of the order of the data.
 */
function settle(node: Node, greatest: boolean): void {
  if (node.children.length === 0) return
  for (const child of node.children) settle(child, greatest)
  node.children = node.children.filter(({ value }) => value > 0)
  if (greatest) node.children.sort((a, b) => b.value - a.value || a.index - b.index)
  const total = node.children.reduce((sum, { value }) => sum + value, 0)
  // Sums of decimals end with a digit too many: 0.1 + 0.2.
  node.value = Number(total.toPrecision(15))
}

/**
 * The slices of a parent as they are drawn: the smallest ones gathered in one, at the end. A slice
 * alone under the thresholds keeps its name.
 *
 * @param node Parent.
 * @param others Thresholds: a share of the parent, a number of slices.
 * @param most Most slices with a color of their own.
 */
export function slicesOf(
  { children, value, dimension }: Node,
  { minShare = 0, maxSlices = 'all' }: NonNullable<PieOptions['others']>,
  most: number,
): Node[] {
  const beyond = Math.min(limitOf(maxSlices), most)
  const greatest = children.toSorted((a, b) => b.value - a.value || a.index - b.index)
  // When every slice is under the share, it tells nothing apart: the number alone counts.
  const least = (greatest[0]?.value ?? 0) >= minShare * value ? minShare * value : 0
  const small = new Set(greatest.filter((one, rank) => rank >= beyond || one.value < least))
  if (small.size < 2) return children
  const gathered = children.filter((one) => small.has(one))
  const sum = gathered.reduce((total, one) => total + one.value, 0)
  const rest: Node = {
    key: OTHERS,
    dimension: gathered[0]?.dimension ?? dimension,
    value: Number(sum.toPrecision(15)),
    children: gathered,
    index: children.length,
  }
  return [...children.filter((one) => !small.has(one)), rest]
}
