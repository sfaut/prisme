/**
 * Ranks period after period: one line per series, a numbered disc at each period, the names at the
 * ends. A line that leaves the ranks shown ends shortly after; one that comes back is joined by a
 * dotted line passing below.
 */

import { limitOf } from '../../settings/words'
import { traceElbow } from '../sankey/elbow'
import { textColorOn } from '../ink'
import { textOfX } from '../kinds'
import { colorOf } from '../legend'
import { type Box, createRoom } from '../room'
import type { Setting } from '../setting'
import { FONT_SIZE, type Scene, type Shape, type Spot, textAt } from '../shapes'
import { cut } from '../texts'
import { isShown, type RankingModel } from './standings'

/**
 * Room of the periods, at the top.
 */
const HEAD = 18

/**
 * Largest radius of a disc, and least one where a rank can be written.
 */
const RADIUS = 10
const WRITTEN = 7

/**
 * Between a disc and a name.
 */
const NEAR = 6

/**
 * Largest share of the width that the names of a side take, and least width for both sides.
 */
const NAMES = 0.3
const WIDE = 480

/**
 * Part of a gap that a line crosses alone before it leaves, or after it comes back.
 */
const ALONE = 0.3

/**
 * A series drawn: its line, then what stands over the lines, and its names at the ends.
 */
export interface BumpLine {
  line: Shape[]
  discs: Shape[]
  names: Shape[]
}

/**
 * Draws the ranks of each period.
 *
 * @param model Figures.
 * @param room Room of the drawing.
 * @param setting Settings and texts.
 */
export function drawBump(
  model: RankingModel,
  room: Box,
  setting: Setting,
): Pick<Scene, 'shapes' | 'spots' | 'plot' | 'bump'> {
  const { figures, ranks, rows } = model
  const { options, measure, theme, size } = setting
  const { maxRanks: most, bend, names, width: thickness } = options.ranking
  const { series, x } = figures
  const last = x.length - 1
  const shown = (index: number, place: number) => isShown(ranks[index]?.[place], limitOf(most))
  const places = [...x.keys()]
  const drawn = [...series.keys()].filter((index) => places.some((place) => shown(index, place)))
  const deepest = drawn.reduce(
    (deep, index) =>
      places.reduce(
        (own, place) => (shown(index, place) ? Math.max(own, rows[index]?.[place] ?? 1) : own),
        deep,
      ),
    1,
  )
  // The dotted lines pass under the last row.
  const comesBack = (index: number) => {
    const own = places.filter((place) => shown(index, place))
    return own.some((place, order) => order > 0 && place > (own[order - 1] as number) + 1)
  }
  const under = drawn.some(comesBack) ? 0.8 : 0

  const high = room.top + HEAD + RADIUS
  const step = Math.max(0, room.bottom - RADIUS - 2 - high) / Math.max(1, deepest - 1 + under)
  const widest = Math.max(0, ...drawn.map((index) => measure(series[index]?.name ?? '')))
  const beside = Math.min(Math.ceil(widest) + RADIUS + NEAR, size.width * NAMES)
  const both = names === 'both' && size.width >= WIDE && last > 0
  const left = both ? beside : RADIUS + 1
  const right = Math.max(left + 1, size.width - beside)
  const gap = last > 0 ? (right - left) / last : 0
  const positions = places.map((place) => (last > 0 ? left + place * gap : (left + right) / 2))
  const spread = last > 0 ? Math.min(step, gap) : step
  const radius =
    deepest > 1 || last > 0 ? Math.min(RADIUS, (deepest > 1 ? spread : gap) / 2 - 1) : RADIUS
  const heightOf = (index: number, place: number) =>
    shown(index, place) ? high + ((rows[index]?.[place] ?? 1) - 1) * step : null
  const below = high + (deepest - 1 + under) * step

  const taken = createRoom()
  const name = (index: number, place: number, ending: boolean): Shape[] => {
    const y = heightOf(index, place)
    if (y === null) return []
    const written = cut(series[index]?.name ?? '', beside - RADIUS - NEAR, measure)
    const at = (positions[place] as number) + (ending ? 1 : -1) * (RADIUS + NEAR)
    const box = {
      left: ending ? at : 0,
      right: ending ? size.width : at,
      top: y - 6,
      bottom: y + 6,
    }
    if (taken.take([box]) < 0) return []
    return [textAt(at, y + FONT_SIZE / 3, written, theme.text, ending ? 'start' : 'end')]
  }
  const spots: Spot[] = []
  const lines = series.map((_, index): BumpLine => {
    const own = places.filter((place) => shown(index, place))
    if (own.length === 0) return { line: [], discs: [], names: [] }
    const color = colorOf(figures, index, setting)
    const pen = {
      fill: 'none',
      stroke: color,
      'stroke-width': thickness,
      'stroke-linecap': 'round',
    }
    const at = (place: number) => ({
      x: positions[place] as number,
      y: heightOf(index, place) as number,
    })
    const parts: string[] = []
    const dotted: string[] = []
    const discs: Shape[] = []
    own.forEach((place, order) => {
      const point = at(place)
      const next = own[order + 1]
      if (order === 0 && place > 0) parts.push(`M${point.x - ALONE * gap},${point.y}H${point.x}`)
      if (next === place + 1) {
        const to = at(next)
        parts.push(
          bend === 0
            ? `M${point.x},${point.y}L${to.x},${to.y}`
            : traceElbow(point, to, thickness, bend).path,
        )
      } else if (place < last) parts.push(`M${point.x},${point.y}H${point.x + ALONE * gap}`)
      if (next !== undefined && next > place + 1) {
        const to = at(next)
        parts.push(`M${to.x - ALONE * gap},${to.y}H${to.x}`)
        dotted.push(passBelow(point.x + ALONE * gap, point.y, to.x - ALONE * gap, to.y, below, gap))
      }
      spots.push({ ...point, place, series: index })
      const rank = String(ranks[index]?.[place])
      if (radius >= 1.5) {
        discs.push({
          name: 'circle',
          attributes: { cx: point.x, cy: point.y, r: radius, fill: color },
        })
      }
      if (radius >= WRITTEN && measure(rank) <= 2 * radius) {
        const ink = setting.ink?.(color) ?? textColorOn(color) ?? theme.surface
        const text = textAt(point.x, point.y + FONT_SIZE / 3, rank, ink, 'middle')
        discs.push({ ...text, attributes: { ...text.attributes, 'font-weight': 600 } })
      }
    })
    const path = (d: string[], more = {}): Shape[] =>
      d.length === 0 ? [] : [{ name: 'path', attributes: { ...pen, ...more, d: d.join('') } }]
    // Round dots, as far from one another as they are wide.
    const dots = { 'stroke-dasharray': `1 ${2 * thickness}` }
    return { line: [...path(dotted, dots), ...path(parts)], discs, names: [] }
  })
  // The first ones are named first, when there is no room for all.
  const ordered = (place: number) =>
    drawn.toSorted((a, b) => (rows[a]?.[place] ?? Infinity) - (rows[b]?.[place] ?? Infinity))
  if (both) ordered(0).forEach((index) => lines[index]?.names.push(...name(index, 0, false)))
  ordered(last).forEach((index) => lines[index]?.names.push(...name(index, last, true)))
  const frame = { left, right, top: high - RADIUS, bottom: Math.max(high, below) + RADIUS }
  return {
    shapes: [
      ...writePeriods(model, positions, room.top, setting),
      ...lines.flatMap(({ line }) => line),
      ...lines.flatMap(({ discs }) => discs),
      ...lines.flatMap(({ names: own }) => own),
    ],
    spots,
    plot: {
      model: figures,
      frame,
      horizontal: false,
      stacked: false,
      positions,
      slot: gap,
      heightOf,
      valueAt: (position) => 1 + (position - high) / Math.max(step, 1),
      rankOf: (index, place) => ranks[index]?.[place] ?? null,
    },
    bump: lines,
  }
}

/**
 * Way of a dotted line, below the ranks shown.
 *
 * @param x1 Start.
 * @param y1 Start.
 * @param x2 End.
 * @param y2 End.
 * @param below Height where it passes.
 * @param gap Between two periods.
 */
function passBelow(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  below: number,
  gap: number,
): string {
  const turn = Math.min(gap * 0.4, (x2 - x1) / 2)
  const half = turn / 2
  return [
    `M${x1},${y1}C${x1 + half},${y1} ${x1 + half},${below} ${x1 + turn},${below}`,
    `H${x2 - turn}C${x2 - half},${below} ${x2 - half},${y2} ${x2},${y2}`,
  ].join('')
}

/**
 * Writes the periods at the top, as many as they have room for, the last one always.
 *
 * @param model Figures.
 * @param positions Position of each period.
 * @param top Top of the drawing.
 * @param setting Texts and colors.
 */
function writePeriods(
  { figures }: RankingModel,
  positions: readonly number[],
  top: number,
  { spec, size, theme, measure, format }: Setting,
): Shape[] {
  const texts = positions.map((_, place) =>
    textOfX(figures, place, (value) => format(value, spec.x?.field ?? '', 'label')),
  )
  const taken = createRoom()
  const last = texts.length - 1
  const gap = last > 0 ? (positions[1] as number) - (positions[0] as number) : size.width
  const widest = Math.max(...texts.map(measure)) * 1.1
  const every = Math.max(1, Math.ceil((widest + FONT_SIZE) / Math.max(gap, 1)))
  return texts.toReversed().flatMap((text, back): Shape[] => {
    if (back % every !== 0) return []
    const half = (measure(text) * 1.1) / 2
    const at = Math.max(half, Math.min(size.width - half, positions[last - back] as number))
    const box = { left: at - half - 4, right: at + half + 4, top, bottom: top + HEAD }
    if (taken.take([box]) < 0) return []
    const shape = textAt(at, top + FONT_SIZE, text, theme.text, 'middle')
    return [{ ...shape, attributes: { ...shape.attributes, 'font-weight': 600 } }]
  })
}
