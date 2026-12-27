/**
 * The figures of a Sankey: the nodes, sources first, and the flows from one to another. A flow
 * goes one way: a loop has no beginning to draw it from, and is refused by a message that names it.
 */

import type { ChartTable, Value } from '../../contracts/data'
import type { ChartSpec, Dimension } from '../../contracts/spec'
import { readNumbers } from '../../data/values'
import { ChartError } from '../../messages'

/**
 * Most flows drawn: beyond, placing them would freeze the page, for a drawing that says nothing.
 */
const MOST_FLOWS = 5_000

/**
 * A node: a value of the sources, of the targets, or of both.
 */
export interface FlowNode {
  key: number | string

  /**
   * Column of its value, for the text of it.
   */
  dimension: Dimension | undefined
}

/**
 * A flow, between two nodes named by their places.
 */
export interface Flow {
  from: number
  to: number
  value: number
}

/**
 * What a Sankey draws, ready to be placed.
 */
export interface SankeyModel {
  nodes: FlowNode[]
  flows: Flow[]

  /**
   * Figure drawn: its name, and its column.
   */
  measure: { name: string; field: string }

  /**
   * What the drawing must tell.
   */
  notes: NonNullable<ChartTable['notes']>
}

/**
 * Prepares a table whose groups are the source, then the target. A missing figure and a zero have
 * no flow; a flow without a source or a target is left out and counted.
 *
 * @param table Answer of the source, checked.
 * @param spec What to draw.
 * @throws ChartError On a loop, a negative figure, a flow given twice, or too many flows.
 */
export function graphOf(table: ChartTable, spec: ChartSpec): SankeyModel {
  const [sources, targets, column] = table.columns
  const figures = readNumbers(column?.values ?? [], column?.name ?? '')
  const kept: { from: number | string; to: number | string; value: number }[] = []
  const seen = new Map<string, number>()
  let without = 0
  figures.forEach((figure, row) => {
    const [from, to] = [sources, targets].map((one): Value => one?.values[row] ?? null)
    const name = `${from ?? '—'} → ${to ?? '—'}`
    if ((figure ?? 0) < 0) throw new ChartError('sankey-negative', { name })
    if (figure === null || figure === 0) return
    if (from === null || from === undefined || to === null || to === undefined) {
      without += 1
      return
    }
    const count = (seen.get(name) ?? 0) + 1
    if (count > 1) throw new ChartError('point-twice', { count, point: `"${name}"` })
    seen.set(name, count)
    kept.push({ from, to, value: figure })
  })

  if (kept.length > MOST_FLOWS) {
    throw new ChartError('sankey-too-many', { count: kept.length, most: MOST_FLOWS })
  }

  const nodes: FlowNode[] = []
  const places = new Map<string, number>()
  const add = (key: number | string, dimension: Dimension | undefined) => {
    if (places.has(String(key))) return
    places.set(String(key), nodes.length)
    nodes.push({ key, dimension })
  }
  for (const { from } of kept) add(from, spec.x)
  for (const { to } of kept) add(to, spec.series)
  const placeOf = (key: number | string) => places.get(String(key)) as number
  const flows = kept.map(({ from, to, value }) => ({ from: placeOf(from), to: placeOf(to), value }))
  const loop = loopIn(nodes.length, flows)
  if (loop !== null) {
    const names = loop.map((place) => String(nodes[place]?.key)).join(' → ')
    throw new ChartError('sankey-loop', { names })
  }
  const [{ field = '' } = {}] = spec.y
  return {
    nodes,
    flows,
    measure: { name: column?.name ?? '', field },
    notes: [
      ...(table.notes ?? []),
      ...(without > 0 ? [{ code: 'sankey-end-missing', count: without }] : []),
    ],
  }
}

/**
 * The nodes of a loop, the first one written again at the end; `null` without any.
 *
 * @param count Number of nodes.
 * @param flows Flows.
 */
function loopIn(count: number, flows: readonly Flow[]): number[] | null {
  const next = Array.from({ length: count }, (): number[] => [])
  for (const { from, to } of flows) next[from]?.push(to)
  const done = new Set<number>()
  for (let start = 0; start < count; start += 1) {
    // A walk of its own, without calls: a chain can be longer than their stack.
    const path = [start]
    const turns = [0]
    const onPath = new Set(path)
    while (path.length > 0) {
      const node = path.at(-1) as number
      const turn = turns.at(-1) as number
      const to = done.has(node) ? undefined : next[node]?.[turn]
      if (to === undefined) {
        done.add(node)
        onPath.delete(node)
        path.pop()
        turns.pop()
        continue
      }
      turns[turns.length - 1] = turn + 1
      if (onPath.has(to)) return [...path.slice(path.indexOf(to)), to]
      if (done.has(to)) continue
      path.push(to)
      turns.push(0)
      onPath.add(to)
    }
  }
  return null
}
