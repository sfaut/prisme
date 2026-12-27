/**
 * Layout of a pie and of a donut: the rings, their labels, the center, and how to read them.
 */

import { limitOf } from '../../settings/words'
import { arc } from 'd3-shape'

import type { Value } from '../../contracts/data'

import { prepareHeadings } from '../headings'
import { prepareLegend } from '../legend'
import { drawNotes } from '../notes'
import { nameOfValue } from '../paint'
import type { Setting } from '../setting'
import type { Scene, Shape } from '../shapes'
import { drawCenter } from './center'
import { drawInside, type Sector } from './inside'
import { labelOf, sliceNameOf, shareOf } from './names'
import { notesOfPie } from './notes'
import { drawOutside, hasSides, OVER, radiusBeside } from './outside'
import { colorsOfSlices, focusOn, placeSlices, depthOf, type Slice, TURN } from './slices'
import { OTHERS, type PieModel } from './tree'

/**
 * Hole of a slice zoomed on, whose name it shows: least share of the radius, and least radius.
 */
const BACK = 0.3
const BACK_LEAST = 32

/**
 * Width of the line that parts two slices, and largest share of a thin slice that it takes.
 */
const PARTING = 1.5
const THIN = 0.3

/**
 * Slices named in the sentence that tells the drawing.
 */
const TOLD = 5

/**
 * Places a pie.
 *
 * @param model Figures.
 * @param setting Settings, size and texts.
 */
export function layoutPie(model: PieModel, setting: Setting): Scene {
  const { options, size, theme } = setting
  const { width, height } = size
  const { pie, interactive } = options
  const focus = focusOn(model, setting.zoom ?? [], setting)
  const zoomed = focus.path.length > 0
  const rings = depthOf(focus.node, limitOf(pie.maxLevels))
  const colorOf = colorsOfSlices(model, setting)
  const headings = prepareHeadings(setting)
  // What the slices are depends on no size, but for those too thin to be seen.
  const place = (radius: number) => placeSlices(focus, rings, radius, colorOf, setting)
  const drafts = place(Math.min(width, height) / 2)
  const isEdge = ({ last }: Slice) => last === rings - 1
  const notes = drawNotes(notesOfPie(model, rings, drafts.filter(isEdge).length, setting), setting)

  const free = height - headings.height - notes.height
  const outside = pie.labels === 'outside' && pie.labelContent.length > 0 && hasSides(width, free)
  const named = outside && rings === 1 && pie.labelContent.includes('name')
  const legend = prepareLegend(
    named ? [] : drafts.filter(({ ring }) => ring === 0).map((slice) => entryOf(slice, setting)),
    { ...setting, size: { width, height: height - notes.height }, above: headings.height },
  )
  const top = headings.height + legend.inset.top
  const bottom = Math.max(top + 1, height - notes.height - legend.inset.bottom)
  const across = width - legend.inset.right
  const whole = focus.node.value
  const inner: Setting = { ...setting, size: { width: across, height } }
  const radius = Math.max(
    1,
    outside
      ? radiusBeside(drafts.filter(isEdge), whole, across, bottom - top, inner)
      : Math.min(across, bottom - top) / 2 - 2,
  )
  const slices = place(radius)
  const circle = { x: across / 2, y: (top + bottom) / 2, radius }
  const least = zoomed ? Math.max(BACK, Math.min(0.6, BACK_LEAST / radius)) : 0
  const hole = radius * Math.max(pie.hole, least)
  const step = (radius - hole) / rings
  const sectors = slices.map(({ start, end, ring, last }): Sector => {
    const [from, to] = [hole + ring * step, hole + (last + 1) * step]
    return { x: circle.x, y: circle.y, start, end, inner: from, outer: to }
  })

  const edge = slices.filter(isEdge)
  const labels = outside
    ? drawOutside(edge, whole, circle, [Math.max(0, top - OVER / 2), bottom], inner)
    : { shapes: [], places: new Map() }
  const texts = slices.flatMap((slice, index): Shape[] => {
    const ends = isEdge(slice)
    if (pie.labels === 'none' || (ends && pie.labels === 'outside')) return []
    const name = sliceNameOf(slice.node, setting)
    const choices = ends ? [labelOf(slice.node, whole, Infinity, setting)] : [name]
    if (ends && pie.labelContent.includes('name')) choices.push(name)
    const shape = drawInside(slice, sectors[index] as Sector, choices, setting)
    return shape === null ? [] : [shape]
  })
  const back: Shape[] =
    zoomed && interactive
      ? [
          {
            name: 'circle',
            attributes: {
              cx: circle.x,
              cy: circle.y,
              r: hole,
              fill: 'none',
              cursor: 'zoom-out',
              'pointer-events': 'all',
            },
          },
        ]
      : []
  return {
    width,
    height,
    label: summaryOf(model, drafts, whole, setting),
    shapes: [
      ...headings.shapes,
      ...legend.shapes,
      ...slices.map((slice, index) => {
        const alone = slice.end - slice.start > TURN - 1e-6
        const thickness = (slice.end - slice.start) * radius * THIN
        return drawSector(sectors[index] as Sector, {
          fill: slice.color,
          ...(slice.opacity < 1 ? { 'fill-opacity': slice.opacity } : {}),
          stroke: theme.surface,
          'stroke-width': alone && rings === 1 ? 0 : Math.min(PARTING, thickness),
          ...(slice.opens && interactive ? { cursor: 'zoom-in' } : {}),
        })
      }),
      ...back,
      ...texts,
      ...labels.shapes,
      ...drawCenter(model, focus, { ...circle, radius: hole }, setting),
      ...notes.shapes,
    ],
    spots: [],
    series: model.root.children.map((node) => ({
      name: nameOfValue(node.key as Value),
      label: sliceNameOf(node, setting),
      color: colorOf(node),
    })),
    plot: null,
    pie: {
      model,
      focus,
      slices,
      sectors,
      hole,
      labels: slices.map((one) => labels.places.get(one)),
    },
  }
}

/**
 * Draws a slice.
 *
 * @param sector Its place.
 * @param attributes Its colors.
 */
export function drawSector(
  { x, y, inner, outer, start, end }: Sector,
  attributes: Shape['attributes'],
): Shape {
  const path = arc()({
    innerRadius: inner,
    outerRadius: outer,
    startAngle: start,
    endAngle: end,
  })
  return {
    name: 'path',
    attributes: { d: path ?? '', transform: `translate(${x},${y})`, ...attributes },
  }
}

/**
 * Line of the legend of a slice.
 *
 * @param slice Slice.
 * @param setting Texts.
 */
function entryOf({ node, color, opacity }: Slice, setting: Setting) {
  const label = sliceNameOf(node, setting)
  return { name: node.key === OTHERS ? label : nameOfValue(node.key), label, color, opacity }
}

/**
 * Says what a pie shows, in a sentence.
 *
 * @param model Figures.
 * @param slices Slices.
 * @param whole Value of the whole circle.
 * @param setting Settings and texts.
 */
function summaryOf(
  { measure }: PieModel,
  slices: readonly Slice[],
  whole: number,
  setting: Setting,
): string {
  const { options, describe } = setting
  const first = slices.filter(({ ring }) => ring === 0)
  const names = first
    .toSorted((a, b) => b.node.value - a.node.value)
    .slice(0, TOLD)
    .map(({ node }) => `${sliceNameOf(node, setting)} ${shareOf(node.value, whole, setting)}`)
  const texts = [options.title.text, options.subtitle.text].filter((text) => text !== '')
  const more = first.length > TOLD ? [`+${first.length - TOLD}`] : []
  const values = { measure: measure.name, names: [...names, ...more].join(', ') }
  return [...texts, describe({ code: 'pie-summary', values })].join('. ')
}
