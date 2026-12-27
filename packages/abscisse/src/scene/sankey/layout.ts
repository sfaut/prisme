/**
 * Layout of a Sankey: the flows, the widest first so that the thin ones pass over them, then the
 * nodes and their names.
 */

import { writerOf } from '../kinds'
import { limitOf } from '../../settings/words'
import { prepareHeadings } from '../headings'
import { drawNotes } from '../notes'
import { nameOfValue, paint } from '../paint'
import { createRoom, type Box } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, textAt, withHalo } from '../shapes'
import { cut } from '../texts'
import type { SankeyModel } from './graph'
import { placeFlows, type PlacedNode } from './places'
import type { SankeyDrawing } from './surface'

/**
 * Between a node and its name, in pixels.
 */
const NEAR = 6

/**
 * Least thickness of a flow: a hair must still be seen.
 */
const LEAST = 1

/**
 * Shares of a name tried when it has no room: shorter, it would say nothing.
 */
const SHORTER = [0.75, 0.5]

/**
 * Flows named in the sentence that tells the drawing.
 */
const TOLD = 5

/**
 * Name of a node.
 *
 * @param model Figures.
 * @param place Its place.
 * @param setting Texts.
 */
export function nodeNameOf({ nodes }: SankeyModel, place: number, { format }: Setting): string {
  const { key = '', dimension } = nodes[place] ?? {}
  return writerOf(format, dimension, 'label')(key)
}

/**
 * Places a Sankey.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 */
export function layoutSankey(model: SankeyModel, setting: Setting): Scene {
  const { options, size, theme, describe } = setting
  const { width, height } = size
  const { border, opacity } = options.sankey
  const headings = prepareHeadings(setting)
  const { crowdedAbove } = options
  const notes = drawNotes(
    [
      ...model.notes.map(({ code, count }) => ({ code, values: { count } })),
      ...(model.nodes.length > limitOf(crowdedAbove)
        ? [{ code: 'crowded', values: { count: model.nodes.length } }]
        : []),
    ].map((message) => ({ text: describe(message), warning: true })),
    setting,
  )
  const top = headings.height + 2
  const bottom = Math.max(top + 1, height - notes.height - 2)
  const placed = placeFlows(model, { left: 0, right: width, top, bottom }, options)
  const names = model.nodes.map(({ key }) => nameOfValue(key))
  const colorOf = (place: number) => paint(options, place, names[place] ?? '')
  // A flow takes the color of where it goes, but at the end, where it tells where it comes from.
  const tints = model.flows.map(({ from, to }) =>
    colorOf((placed.nodes[to]?.leaving.length ?? 0) > 0 ? to : from),
  )
  const drawing: SankeyDrawing = {
    ...placed,
    model,
    tints,
    colors: model.nodes.map((_, place) => colorOf(place)),
    ...namesOf(model, placed.nodes, placed.columns, setting),
  }
  const order = [...placed.flows.keys()].toSorted(
    (a, b) => (placed.flows[b]?.width ?? 0) - (placed.flows[a]?.width ?? 0),
  )
  return {
    width,
    height,
    label: summaryOf(model, setting),
    shapes: [
      ...headings.shapes,
      ...order.flatMap((place): Shape[] => {
        const line = drawFlow(drawing, place, { 'stroke-opacity': opacity })
        if (border === 0) return [line]
        const thickness = (line.attributes['stroke-width'] as number) + 2 * border
        const edge = { stroke: theme.surface, 'stroke-width': thickness, 'stroke-opacity': 1 }
        return [{ ...line, attributes: { ...line.attributes, ...edge } }, line]
      }),
      ...placed.nodes.map((box, place) => drawNode(box, { fill: colorOf(place) })),
      ...drawing.names,
      ...notes.shapes,
    ],
    spots: [],
    series: names.map((name, place) => ({
      name,
      label: nodeNameOf(model, place, setting),
      color: colorOf(place),
    })),
    plot: null,
    sankey: { ...drawing, order },
  }
}

/**
 * Draws a flow.
 *
 * @param drawing Flows placed.
 * @param place Its place.
 * @param attributes How it is drawn.
 */
export function drawFlow(
  { flows, tints }: Pick<SankeyDrawing, 'flows' | 'tints'>,
  place: number,
  attributes: Shape['attributes'],
): Shape {
  const { path = '', width = 0 } = flows[place] ?? {}
  const line = { d: path, fill: 'none', stroke: tints[place] ?? 'currentColor' }
  return {
    name: 'path',
    attributes: { ...line, 'stroke-width': Math.max(LEAST, width), ...attributes },
  }
}

/**
 * Draws a node.
 *
 * @param box Its place.
 * @param attributes How it is drawn.
 */
export function drawNode(
  { left, right, top, bottom }: Box,
  attributes: Shape['attributes'],
): Shape {
  const height = Math.max(LEAST, bottom - top)
  return {
    name: 'rect',
    attributes: { x: left, y: top, width: right - left, height, ...attributes },
  }
}

/**
 * Names beside the nodes: at their right, at their left for the last column. A name that would
 * cover a node or another name is cut, then left to the tooltip; the greatest nodes are named
 * first.
 *
 * @param model Figures.
 * @param nodes Nodes placed.
 * @param columns Number of columns.
 * @param setting Settings and texts.
 */
function namesOf(
  model: SankeyModel,
  nodes: readonly PlacedNode[],
  columns: number,
  setting: Setting,
): { names: Shape[]; boxes: (Box | undefined)[] } {
  const { options, theme, measure, format } = setting
  const taken = createRoom()
  for (const node of nodes) taken.force(node)
  const boxes: (Box | undefined)[] = nodes.map(() => undefined)
  const weight = ({ received, sent }: PlacedNode) => Math.max(received, sent)
  const order = [...nodes.keys()].toSorted(
    (a, b) => weight(nodes[b] as PlacedNode) - weight(nodes[a] as PlacedNode),
  )
  const names = order.flatMap((place): Shape[] => {
    const node = nodes[place] as PlacedNode
    const last = columns > 1 && node.column === columns - 1
    const y = (node.top + node.bottom) / 2 + FONT_SIZE / 3
    const name = nodeNameOf(model, place, setting)
    const figure = format(weight(node), model.measure.field, 'label')
    const texts = [
      ...(options.valueLabels.show === 'none' ? [] : [`${name} ${figure}`]),
      name,
      ...SHORTER.map((share) => cut(name, measure(name) * share, measure)),
    ]
    const places = texts.map((text): Box => {
      const width = measure(text)
      const x = last ? node.left - NEAR - width : node.right + NEAR
      return { left: x, right: x + width, top: y - FONT_SIZE + 1, bottom: y + 3 }
    })
    const found = taken.take(places)
    const box = places[found]
    if (box === undefined) return []
    boxes[place] = box
    return [withHalo(textAt(box.left, y, texts[found] as string, theme.text), theme)]
  })
  return { names, boxes }
}

/**
 * Says what a Sankey shows, in a sentence.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
function summaryOf(model: SankeyModel, setting: Setting): string {
  const { options, format, describe } = setting
  const { flows, measure } = model
  const greatest = flows.toSorted((a, b) => b.value - a.value).slice(0, TOLD)
  const names = greatest.map(
    ({ from, to, value }) =>
      `${nodeNameOf(model, from, setting)} → ${nodeNameOf(model, to, setting)} ${format(value, measure.field, 'label')}`,
  )
  const more = flows.length > TOLD ? [`+${flows.length - TOLD}`] : []
  const headings = [options.title.text, options.subtitle.text].filter((text) => text !== '')
  const values = { measure: measure.name, names: [...names, ...more].join(', ') }
  return [...headings, describe({ code: 'sankey-summary', values })].join('. ')
}
