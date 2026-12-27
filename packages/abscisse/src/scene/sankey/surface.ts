/**
 * Reading of a Sankey: the node or the flow under the pointer. With the keyboard, up and down go
 * along a column or along the flows of a node, left and right follow the flows.
 */

import type { Picked } from '../../contracts/chart'
import type { Box } from '../room'
import type { Setting } from '../setting'
import type { Shape } from '../shapes'
import type { Surface, TooltipContent } from '../surface'
import { distanceTo } from './elbow'
import type { SankeyModel } from './graph'
import { drawFlow, nodeNameOf } from './layout'
import type { PlacedFlow, PlacedNode } from './places'

/**
 * Around a thin flow, where the pointer still finds it.
 */
const REACH = 3

/**
 * How much more opaque the flows read are.
 */
const LIT = 0.3

/**
 * A Sankey drawn, for what follows the pointer.
 */
export interface SankeyDrawing {
  model: SankeyModel
  nodes: PlacedNode[]
  flows: PlacedFlow[]

  /**
   * Color of each node, and of each flow.
   */
  colors: string[]
  tints: string[]

  /**
   * Names of the nodes, and where each one stands.
   */
  names: Shape[]
  boxes: (Box | undefined)[]
}

/**
 * Tells what is chosen at a place: a flow by its two ends, a node by its value.
 *
 * @param drawing Drawing.
 * @param place Place: the nodes, then the flows.
 */
export function pickedAt({ model }: SankeyDrawing, place: number): Picked {
  const { nodes, flows } = model
  const flow = flows[place - nodes.length]
  if (flow === undefined) return { x: nodes[place]?.key ?? null }
  return { x: nodes[flow.from]?.key ?? null, series: String(nodes[flow.to]?.key) }
}

/**
 * Makes a Sankey readable. Its places are those of its nodes, then those of its flows.
 *
 * @param drawing Drawing, and its flows in the order they are drawn.
 * @param setting Settings and texts.
 */
export function sankeySurface(
  drawing: SankeyDrawing & { order: readonly number[] },
  setting: Setting,
): Surface {
  const { model, nodes, flows, boxes, order } = drawing
  const at = (place: number) => ({ place, series: -1 })
  const flowAt = (index: number | undefined, otherwise: number) =>
    index === undefined ? otherwise : nodes.length + index
  // Column by column, each one from the top.
  const sorted = [...nodes.keys()].toSorted((a, b) => {
    const [one, other] = [nodes[a] as PlacedNode, nodes[b] as PlacedNode]
    return one.column - other.column || one.top - other.top
  })
  const holds = (box: Box | undefined, x: number, y: number, more = 0) =>
    box !== undefined &&
    x >= box.left - more &&
    x <= box.right + more &&
    y >= box.top - more &&
    y <= box.bottom + more

  /**
   * The node or the flow under a position, `null` out of them.
   *
   * @param x Position.
   * @param y Position.
   */
  function find(x: number, y: number) {
    const node = nodes.findIndex(
      (box, place) => holds(box, x, y, REACH) || holds(boxes[place], x, y),
    )
    if (node >= 0) return at(node)
    // The last ones drawn are over the others.
    const flow = order.findLast(
      (place) =>
        distanceTo(flows[place]?.points ?? [], { x, y }) <=
        Math.max(REACH, (flows[place]?.width ?? 0) / 2),
    )
    return flow === undefined ? null : at(nodes.length + flow)
  }

  /**
   * Where a key leads.
   *
   * @param key Key.
   * @param place Place read.
   */
  function next(key: string, place: number): number | undefined {
    const flow = model.flows[place - nodes.length]
    const widest = (list: readonly number[]) =>
      list.toSorted((a, b) => (flows[b]?.width ?? 0) - (flows[a]?.width ?? 0))[0]
    if (flow !== undefined) {
      const beside = nodes[flow.from]?.leaving ?? []
      const index = beside.indexOf(place - nodes.length)
      const moves: Record<string, number | undefined> = {
        ArrowLeft: flow.from,
        ArrowRight: flow.to,
        ArrowUp: flowAt(beside[Math.max(0, index - 1)], place),
        ArrowDown: flowAt(beside[index + 1], place),
      }
      return moves[key]
    }
    const node = nodes[place] as PlacedNode
    const column = sorted.filter((one) => nodes[one]?.column === node.column)
    const index = column.indexOf(place)
    const moves: Record<string, number | undefined> = {
      ArrowLeft: flowAt(widest(node.coming), place),
      ArrowRight: flowAt(widest(node.leaving), place),
      ArrowUp: column[Math.max(0, index - 1)],
      ArrowDown: column[index + 1] ?? place,
    }
    return moves[key]
  }

  return {
    orientation: 'horizontal',
    places: [...sorted, ...flows.map((_, flow) => nodes.length + flow)],
    find,
    pick: find,
    beside({ place }) {
      const node = nodes[place]
      if (node !== undefined) return { x: node.right, y: (node.top + node.bottom) / 2 }
      const { points = [] } = flows[place - nodes.length] ?? {}
      return points[Math.floor(points.length / 2)] ?? { x: 0, y: 0 }
    },
    move(key, reading) {
      const place = reading?.place ?? null
      if (key === 'Home') return at(sorted[0] ?? 0)
      if (key === 'End') return at(sorted.at(-1) ?? 0)
      if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(key)) return null
      return at(place === null ? (sorted[0] ?? 0) : (next(key, place) ?? place))
    },
    content: ({ place }) => tellPlace(drawing, place, setting),
    guides({ place }) {
      const node = nodes[place]
      const lit = node === undefined ? [place - nodes.length] : [...node.coming, ...node.leaving]
      const shapes = lit.map((flow) => drawFlow(drawing, flow, { 'stroke-opacity': LIT }))
      // The names stay over the flows.
      return { under: [], over: [...shapes, ...drawing.names] }
    },
  }
}

/**
 * Writes what the tooltip says of a flow, its figure and its share of each end, or of a node, its
 * figure, and what it receives and sends when they differ.
 *
 * @param drawing Drawing.
 * @param place Place.
 * @param setting Settings and texts.
 */
function tellPlace(drawing: SankeyDrawing, place: number, setting: Setting): TooltipContent {
  const { model, nodes, colors, tints } = drawing
  const { format, describe } = setting
  const { name, field } = model.measure
  const write = (value: number) => format(value, field, 'tooltip')
  const row = (label: string, value: string, color = '') => ({
    name: label,
    color,
    value,
    share: '',
    pointed: false,
  })
  const flow = model.flows[place - nodes.length]
  if (flow === undefined) {
    const { received = 0, sent = 0 } = nodes[place] ?? {}
    const both = received > 0 && sent > 0 && received !== sent
    const of = (code: string, value: number) => row(describe({ code, values: {} }), write(value))
    return {
      title: nodeNameOf(model, place, setting),
      rows: both
        ? [
            { ...of('sankey-received', received), color: colors[place] ?? '' },
            { ...of('sankey-sent', sent), color: colors[place] ?? '' },
          ]
        : [row(name, write(Math.max(received, sent)), colors[place])],
      total: null,
      more: 0,
    }
  }
  const { from, to, value } = flow
  const share = (end: number, whole: number) =>
    row(
      describe({ code: 'share-of', values: { name: nodeNameOf(model, end, setting) } }),
      format(whole > 0 ? (100 * value) / whole : 0, field, 'share'),
    )
  return {
    title: `${nodeNameOf(model, from, setting)} → ${nodeNameOf(model, to, setting)}`,
    rows: [
      row(name, write(value), tints[place - nodes.length]),
      share(from, nodes[from]?.sent ?? 0),
      share(to, nodes[to]?.received ?? 0),
    ],
    total: null,
    more: 0,
  }
}
