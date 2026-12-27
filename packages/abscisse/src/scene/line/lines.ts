/**
 * Drawing of the lines: one line per series, with its area and its points. The areas come
 * first, then the lines, then the points: what a series shows is never covered by the area of
 * another.
 */

import type { Missing } from '../stack'
import type { Ends } from '../../dates/coverage'
import type { CompleteOptions } from '../../settings/schema'
import type { Frame, NumberScale } from '../axes'
import type { Model } from '../model'
import { isDense, reduce } from '../reduce'
import { paint } from '../paint'
import type { Shape, Spot, Theme } from '../shapes'
import type { Layer } from '../stack'
import {
  crop,
  flatten,
  HAIR,
  type Mark,
  type Position,
  traceArea,
  traceAreaWithin,
  traceLine,
  traceWithin,
} from '../trace'

/**
 * Radius of a point, and width of the ring that parts it from the lines.
 */
const POINT = 3.5
const RING = 1.5

/**
 * Dashes of a slice covered in part, and of the way over a missing figure.
 */
const PARTIAL = '4 4'
const MISSING = '2 5'

/**
 * What the lines are drawn from.
 */
export interface LinesInput {
  model: Model
  layers: readonly Layer[]

  /**
   * Position of each value of X.
   */
  positions: readonly number[]
  scale: NumberScale
  frame: Frame

  /**
   * First and last slices covered in part, drawn dashed.
   */
  ends: Ends
  stacked: boolean
  options: CompleteOptions
  theme: Theme
}

/**
 * A point drawn, and its place on X.
 */
interface PlacedMark extends Mark {
  place: number
}

/**
 * Draws the lines, and gives their points.
 *
 * @param input Figures placed, and settings.
 */
export function drawLines(input: LinesInput): {
  shapes: Shape[]
  spots: Spot[]
  reduced: boolean
} {
  const { model, layers, options, stacked } = input
  const areas: Shape[] = []
  const lines: Shape[] = []
  const points: Shape[] = []
  const spots: Spot[] = []
  const filled = hasArea(options.line.area, stacked)
  const dense = isDense(input.positions.length, input.frame.right - input.frame.left)
  layers.forEach((layer, index) => {
    const series = model.series[index] as Model['series'][number]
    const color = paint(options, series.color, series.name)
    const marks = marksOf(layer, input, dense)
    const runs = runsOf(marks, options.line.missing)
    const curve = dense ? 'straight' : options.line.curve
    if (filled) {
      const fill = { fill: color, 'fill-opacity': options.line.areaOpacity }
      const traces = runs.filter((run) => run.length > 1).map((run) => traceFill(run, curve, input))
      const d = traces.join('')
      if (d !== '') areas.push({ name: 'path', attributes: { d, ...fill } })
    }
    const pen = { fill: 'none', stroke: color, 'stroke-width': options.line.width }
    for (const { d, dash } of strokesOf(marks, runs, curve, input)) {
      const style = { d, ...pen, 'stroke-linejoin': 'round' }
      lines.push({
        name: 'path',
        attributes: dash === '' ? style : { ...style, 'stroke-dasharray': dash },
      })
    }
    const drawn = runs.flat().filter((mark) => isWithin(mark, input.frame))
    points.push(...discsOf(runs, drawn, color, dense, input))
    for (const { x, y, place } of drawn) {
      if (series.values[place] !== null) spots.push({ x, y, place, series: index })
    }
  })
  return { shapes: [...areas, ...lines, ...points], spots, reduced: dense }
}

/**
 * Whether the areas are filled.
 *
 * @param area Setting of the areas.
 * @param stacked Whether the series are added up.
 */
export function hasArea(area: CompleteOptions['line']['area'], stacked: boolean): boolean {
  return area === 'auto' ? stacked : area
}

/**
 * Whether a point lies in the room of the figures.
 *
 * @param mark Point.
 * @param frame Room.
 */
function isWithin({ x, y }: Mark, { left, right, top, bottom }: Frame): boolean {
  return x >= left - HAIR && x <= right + HAIR && y >= top - HAIR && y <= bottom + HAIR
}

/**
 * Points of a series, `null` where it has none. Of a line with far more points than pixels, those
 * that shape it are kept.
 *
 * @param layer Figures of the series.
 * @param input Positions and scale.
 * @param dense Whether there are more points than the screen can show.
 */
function marksOf(layer: Layer, input: LinesInput, dense: boolean): (PlacedMark | null)[] {
  const { positions, scale } = input
  const lines = input.stacked ? [layer.top, layer.base] : [layer.top]
  const places = dense ? reduce(positions, lines) : [...positions.keys()]
  return places.map((place) => {
    const top = layer.top[place] ?? null
    if (top === null) return null
    const base = scale.at(layer.base[place] as number)
    const y = scale.at(top)
    if (!Number.isFinite(y)) return null
    // On a logarithmic axis, 0 has no position: the area starts from the bottom.
    const floor = Number.isFinite(base) ? base : input.frame.bottom
    return { x: positions[place] as number, y, base: floor, place }
  })
}

/**
 * Points joined to one another, run by run: a missing one parts two runs, unless they are joined.
 *
 * @param marks Points of a series.
 * @param missing What the settings do of a missing figure.
 */
function runsOf(marks: readonly (PlacedMark | null)[], missing: Missing): PlacedMark[][] {
  const runs: PlacedMark[][] = [[]]
  for (const mark of marks) {
    if (mark !== null) runs.at(-1)?.push(mark)
    else if (missing !== 'join' && runs.at(-1)?.length !== 0) runs.push([])
  }
  return runs.filter((run) => run.length > 0)
}

/**
 * Trace of the area of a run.
 *
 * @param run Points.
 * @param curve Curve of its edges.
 * @param input Room of the figures.
 */
function traceFill(
  run: readonly PlacedMark[],
  curve: CompleteOptions['line']['curve'],
  { frame }: LinesInput,
): string {
  const inside = run.every(
    (mark) => isWithin(mark, frame) && isWithin({ ...mark, y: mark.base }, frame),
  )
  return inside ? traceArea(run, curve) : traceAreaWithin(run, curve, frame)
}

/**
 * Strokes of a series: solid, then dashed where a slice is covered in part, or where the line
 * passes over a missing figure.
 *
 * @param marks Points of the series, `null` where one is missing.
 * @param runs The same, run by run.
 * @param curve Its curve.
 * @param input Room, settings and slices covered in part.
 */
function strokesOf(
  marks: readonly (PlacedMark | null)[],
  runs: readonly (readonly PlacedMark[])[],
  curve: CompleteOptions['line']['curve'],
  input: LinesInput,
): { d: string; dash: string }[] {
  const { frame, ends, positions, options } = input
  const lines = runs.filter((run) => run.length > 1)
  const known = marks.filter((mark) => mark !== null)
  const bridged = options.line.missing === 'dashed' && runs.length > 1
  const partial = ends.first < 1 || ends.last < 1
  if (!partial && !bridged && known.every((mark) => isWithin(mark, frame))) {
    const d = lines.map((run) => traceLine(run, curve)).join('')
    return d === '' ? [] : [{ d, dash: '' }]
  }
  const from = ends.first < 1 ? (positions[1] ?? frame.right) : frame.left
  const to = ends.last < 1 ? (positions.at(-2) ?? frame.left) : frame.right
  const flat = lines.map((run) =>
    flatten(
      run.map(({ x, y }) => [x, y] as const),
      curve,
    ),
  )
  const trace = (paths: readonly Position[][], a: number, z: number) =>
    paths
      .flatMap((path) => crop(path, 0, a, z))
      .map((path) => traceWithin(path, frame))
      .join('')
  // With two slices, one of them covered in part, the only segment is dashed.
  const solid = from < to ? trace(flat, from, to) : ''
  const dashed =
    from < to
      ? (ends.first < 1 ? trace(flat, frame.left, from) : '') +
        (ends.last < 1 ? trace(flat, to, frame.right) : '')
      : trace(flat, frame.left, frame.right)
  const strokes = [
    { d: solid, dash: '' },
    { d: dashed, dash: PARTIAL },
  ]
  if (bridged) {
    const whole = [
      flatten(
        known.map(({ x, y }) => [x, y] as const),
        curve,
      ),
    ]
    const bridges = runs.slice(1).map((run, index) => {
      const before = runs[index]?.at(-1) as PlacedMark
      return trace(whole, before.x, (run[0] as PlacedMark).x)
    })
    strokes.push({ d: bridges.join(''), dash: MISSING })
  }
  return strokes.filter(({ d }) => d !== '')
}

/**
 * Discs of the points: all of them when the settings ask for it, else those without a neighbour,
 * which make no line.
 *
 * @param runs Points of the series, run by run.
 * @param drawn Points within the room of the figures.
 * @param color Color of the series.
 * @param dense Whether the points are too many to be shown one by one.
 * @param input Settings and colors.
 */
function discsOf(
  runs: readonly (readonly PlacedMark[])[],
  drawn: readonly PlacedMark[],
  color: string,
  dense: boolean,
  { options, theme }: LinesInput,
): Shape[] {
  const disc = ({ x, y }: PlacedMark, r: number, ring: number): Shape => ({
    name: 'circle',
    attributes: { cx: x, cy: y, r, fill: color, stroke: theme.surface, 'stroke-width': ring },
  })
  if (options.line.points === 'all' && !dense) return drawn.map((mark) => disc(mark, POINT, RING))
  const alone = new Set(runs.filter((run) => run.length === 1).map(([mark]) => mark))
  return drawn
    .filter((mark) => alone.has(mark))
    .map((mark) => disc(mark, options.line.width + 1, 0))
}
