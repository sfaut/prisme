/**
 * Places of the nodes and of the flows of a Sankey, computed by `d3-sankey`. The thickness of a
 * flow follows its value; the gap between the flows of a node lengthens the node.
 */

import { sankey, sankeyJustify, type SankeyLink, type SankeyNode } from 'd3-sankey'

import type { CompleteOptions } from '../../settings/schema'
import type { Box } from '../room'
import { type Elbow, traceElbow } from './elbow'
import type { SankeyModel } from './graph'

/**
 * Largest share of the height that the gaps take: the rest is for the values.
 */
const GAPS = 0.5

/**
 * A node placed.
 */
export interface PlacedNode extends Box {
  /**
   * Column, from the left.
   */
  column: number

  /**
   * What it receives, and what it sends.
   */
  received: number
  sent: number

  /**
   * Flows that leave it and that come to it, from the top.
   */
  leaving: number[]
  coming: number[]
}

/**
 * A flow placed.
 */
export interface PlacedFlow extends Elbow {
  width: number
}

type Node = SankeyNode<{ place: number }, { place: number }>
type Link = SankeyLink<{ place: number }, { place: number }>

/**
 * Places a Sankey in a room.
 *
 * @param model Figures.
 * @param room Room of the nodes.
 * @param options Settings.
 */
export function placeFlows(
  { nodes, flows }: SankeyModel,
  { left, right, top, bottom }: Box,
  { sankey: settings }: CompleteOptions,
): { nodes: PlacedNode[]; flows: PlacedFlow[]; columns: number } {
  const height = bottom - top
  const nodeWidth = Math.min(settings.nodeWidth, (right - left) / 4)
  const run = (padding: number, margin: number, iterations?: number) => {
    const make = sankey<{ place: number }, { place: number }>()
      .nodeAlign(sankeyJustify)
      .nodeWidth(nodeWidth)
      .nodePadding(padding)
      .extent([
        [left, top + margin],
        [right, Math.max(top + margin + 1, bottom - margin)],
      ])
    if (iterations !== undefined) make.iterations(iterations)
    return make({
      nodes: nodes.map((_, place) => ({ place })),
      links: flows.map(({ from, to, value }, place) => ({
        source: from,
        target: to,
        value,
        place,
      })),
    })
  }
  // The columns first: how many nodes they hold tells how much the gaps can take.
  const draft = run(0, 0, 0)
  const starts = [...new Set(draft.nodes.map(({ x0 = 0 }) => x0))].toSorted((a, b) => a - b)
  const columnOf = ({ x0 = 0 }: Node) => starts.indexOf(x0)
  const counts = starts.map(() => 0)
  let most = 1
  for (const node of draft.nodes) {
    counts[columnOf(node)] = (counts[columnOf(node)] ?? 0) + 1
    most = Math.max(most, node.sourceLinks?.length ?? 0, node.targetLinks?.length ?? 0)
  }
  const highest = counts.reduce((all, one) => Math.max(all, one), 1)
  const spread = (most - 1) * settings.gap
  const wanted = highest * spread + (highest - 1) * settings.nodeGap
  const ratio = wanted > 0 ? Math.min(1, (GAPS * height) / wanted) : 1
  const gap = settings.gap * ratio
  const graph = run((settings.nodeGap + spread) * ratio, (spread * ratio) / 2)

  const placed: PlacedNode[] = []
  const lines: PlacedFlow[] = []
  // The flows stay in the middle of their node, a gap between each.
  const shift = (list: readonly Link[], link: Link) =>
    (list.indexOf(link) - (list.length - 1) / 2) * gap
  const places = (list: readonly Link[] = []) => list.map(({ place }) => place)
  const sum = (list: readonly Link[] = []) =>
    Number(list.reduce((total, { value }) => total + value, 0).toPrecision(15))
  for (const node of graph.nodes) {
    const { sourceLinks = [], targetLinks = [], x0 = 0, x1 = 0, y0 = 0, y1 = 0 } = node
    const more = (Math.max(1, sourceLinks.length, targetLinks.length) - 1) * gap
    placed[node.place] = {
      left: x0,
      right: x1,
      top: y0 - more / 2,
      bottom: y1 + more / 2,
      column: columnOf(node),
      received: sum(targetLinks),
      sent: sum(sourceLinks),
      leaving: places(sourceLinks),
      coming: places(targetLinks),
    }
  }
  for (const link of graph.links) {
    const [source, target] = [link.source as Node, link.target as Node]
    const width = link.width ?? 0
    const from = {
      x: source.x1 ?? 0,
      y: (link.y0 ?? 0) + shift(source.sourceLinks ?? [], link),
    }
    const to = { x: target.x0 ?? 0, y: (link.y1 ?? 0) + shift(target.targetLinks ?? [], link) }
    lines[link.place] = { ...traceElbow(from, to, width, settings.bend), width }
  }
  return { nodes: placed, flows: lines, columns: counts.length }
}
