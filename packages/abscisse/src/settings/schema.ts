/**
 * The settings of a chart: for each key of `ChartOptions`, its default and what it accepts. The
 * type of the schema follows the contract: a key added there without its rule does not compile.
 */

import type { ChartOptions, Reference, Size } from '../contracts/options'
import { DEFAULT_COLORS } from './colors'
import { layoutRule, shapeRule, readZone, readTarget } from './marks'
import {
  choice,
  above,
  color,
  flag,
  isRecord,
  list,
  named,
  number,
  numberOr,
  refused,
  refuseUnknown,
  type Rule,
  type Schema,
  settle,
  type Settled,
  text,
  whole,
} from './rules'

/**
 * Settings of a chart, all there.
 */
export type CompleteOptions = Settled<ChartOptions>

const SIZE: Schema<Size> = { width: number(640, 1), height: number(300, 1) }

/**
 * The size of the container, or one of its own, whose two sides are given.
 */
const size: Rule<'container' | Size> = {
  fallback: 'container',
  read(value, path) {
    if (value === 'container') return value
    if (!isRecord(value) || value.width === undefined || value.height === undefined) {
      throw refused(path, value, '"container", or { width: 640, height: 300 }')
    }
    return settle(SIZE, value, path)
  },
}

/**
 * Reads a fixed line.
 *
 * @param value Line given.
 * @param path Its name.
 */
function readReference(value: unknown, path: string): Reference {
  if (!isRecord(value)) throw refused(path, value, '{ axis: "y", at: 1200 }')
  refuseUnknown(value, ['axis', 'at', 'label', 'color'], path)
  const { at } = value
  if (typeof at !== 'string' && !Number.isFinite(at)) {
    throw refused(`${path}.at`, at, 'a number, or the text of a value of X')
  }
  return {
    axis: choice('y', ['x', 'y']).read(value.axis, `${path}.axis`),
    at: at as number | string,
    label: value.label === undefined ? '' : text('').read(value.label, `${path}.label`),
    color: value.color === undefined ? 'auto' : color('auto').read(value.color, `${path}.color`),
  }
}

/**
 * Rules of an axis.
 *
 * @param grid Whether its lines cross the drawing by default.
 */
const axis = (grid: boolean) => ({
  title: text(''),
  min: numberOr('auto', number(0)),
  max: numberOr('auto', number(0)),
  fromZero: flag(false),
  scale: choice('linear', ['linear', 'log']),
  grid: flag(grid),
  labels: {
    overflow: choice('auto', ['auto', 'thin', 'rotate', 'wrap', 'truncate']),
    maxLength: number(90, 0),
  },
})

/**
 * Rules of a guide.
 *
 * @param line What it draws by default.
 */
const guide = (line: 'auto' | 'none') => ({
  line: choice(line, ['auto', 'none', 'solid', 'dashed', 'band']),
  label: flag(false),
})

/**
 * Rules of the title, or of the subtitle.
 *
 * @param height Height of its letters by default.
 * @param bold Whether they are bold by default.
 */
const heading = (height: number, bold: boolean) => ({
  text: text(''),
  align: choice('left', ['left', 'center', 'right']),
  fontSize: number(height, 1),
  bold: flag(bold),
  color: color('auto'),
})

/**
 * Most marks of a drawing: beyond, they are no longer told apart, and slow the page.
 */
export const MAX_MARKS = 5000

/**
 * What a line, or the outline of a radar, does where a value is missing.
 */
const MISSING = choice('cut', ['cut', 'zero', 'join', 'dashed'])

const SCHEMA: Schema<ChartOptions> = {
  size,
  interactive: flag(true),
  colors: list([...DEFAULT_COLORS], (value, path) => color('#000000').read(value, path)),
  colorsByName: named((value, path) => color('#000000').read(value, path)),
  line: {
    width: number(2, 0),
    curve: choice('straight', ['straight', 'smooth', 'step']),
    points: choice('none', ['none', 'all']),
    area: choice('auto', ['auto', true, false]),
    areaOpacity: number(0.25, 0, 1),
    missing: MISSING,
  },
  bar: { maxWidth: number(40, 1), cornerRadius: number(1, 0) },
  histogram: { count: whole(20, 1), empty: choice('zero', ['zero', 'omit']) },
  pie: {
    hole: number(0, 0, 0.95),
    center: choice('total', ['none', 'total', 'title', 'both']),
    labels: choice('outside', ['outside', 'inside', 'none']),
    labelContent: list(['name', 'share'], (value, path) =>
      choice('name', ['name', 'value', 'share']).read(value, path),
    ),
    others: { minShare: number(0.02, 0, 1), maxSlices: numberOr('all', whole(8, 1), 8) },
    maxLevels: numberOr('all', whole(1, 1)),
  },
  ranking: {
    maxRanks: numberOr('all', whole(1, 1)),
    bend: number(0.5, 0, 1),
    names: choice('both', ['both', 'end']),
    difference: flag(false),
    width: number(3, 0),
    faded: flag(true),
  },
  sankey: {
    gap: number(0, 0),
    bend: number(0.7, 0, 1),
    border: number(1, 0),
    opacity: number(0.45, 0, 1),
    nodeGap: number(18, 0),
    nodeWidth: number(12, 1),
  },
  radar: {
    width: number(2, 0),
    points: choice('none', ['none', 'all']),
    area: flag(true),
    areaOpacity: number(0.25, 0, 1),
    missing: MISSING,
  },
  funnel: {
    cornerRadius: number(1, 0),
    joined: flag(true),
    shares: choice('both', ['both', 'first', 'previous', 'none']),
  },
  gauge: {
    min: number(0),
    max: numberOr('auto', number(0)),
    sweep: number(270, 90, 360),
    shape: choice('arc', ['arc', 'needle']),
    thickness: numberOr('auto', number(0.26, 0.01, 0.95)),
    rounded: flag(false),
    ticks: flag(false),
    zones: list([], readZone),
    targets: list([], readTarget),
    value: flag(true),
  },
  unit: {
    shape: shapeRule,
    layout: layoutRule,
    by: choice('value', ['value', 'share']),
    perMark: numberOr('auto', above(1)),
    maxMarks: whole(400, 1, MAX_MARKS),
    marks: whole(100, 1, MAX_MARKS),
    whole: numberOr('auto', above(1)),
    marksPerRow: numberOr('auto', whole(1, 1)),
    fill: choice('auto', ['auto', 'down', 'up', 'right']),
    sweep: numberOr('auto', number(360, 1, 360)),
    hole: numberOr('auto', number(0, 0, 0.9)),
    rows: numberOr('auto', whole(1, 1)),
    rotation: number(0, -360, 360),
    neckWidth: number(0.28, 0.02, 1),
    neckHeight: number(0.4, 0, 0.95),
    partsPerRow: numberOr('auto', whole(1, 1)),
    names: flag(true),
    gap: number(0.15, 0, 0.9),
  },
  heatmap: {
    layout: choice('grid', ['grid', 'calendar']),
    shape: choice('square', ['square', 'circle', 'diamond', 'hexagon']),
    diverging: choice('auto', ['auto', true, false]),
    midpoint: number(0),
    color: color('auto'),
    colorBelow: color('auto'),
    shades: numberOr('auto', whole(1, 1, 12)),
    stretched: flag(false),
    min: numberOr('auto', number(0)),
    max: numberOr('auto', number(0)),
    gap: number(2, 0),
    cornerRadius: number(2, 0),
  },
  crowdedAbove: numberOr('none', whole(50, 1), 50),
  edges: choice('extent', ['extent', 'full']),
  title: heading(16, true),
  subtitle: heading(13, false),
  axes: { x: axis(false), y: axis(true) },
  guides: { x: guide('auto'), y: guide('none') },
  references: list([], readReference),
  valueLabels: {
    show: choice('none', ['none', 'all', 'last', 'extremes']),
    overlap: choice('hide', ['hide', 'keep']),
  },
  legend: { place: choice('top', ['top', 'right', 'bottom', 'none']), singleSeries: flag(false) },
  tooltip: {
    trigger: choice('x', ['x', 'mark', 'none']),
    place: choice('pointer', ['pointer', 'beside', 'over']),
    values: choice('all', ['all', 'pointed']),
    sort: choice('series', ['series', 'value']),
    background: choice('dark', ['dark', 'page']),
    opacity: number(0.85, 0, 1),
    swatch: flag(true),
    total: flag(false),
    shares: flag(false),
  },
}

/**
 * Completes and checks the settings of a chart.
 *
 * @param options Settings given.
 * @throws ChartError On an unknown key or a refused value, which it names.
 */
export function completeOptions(options: ChartOptions | undefined): CompleteOptions {
  return settle<ChartOptions>(SCHEMA, options, 'options')
}

/**
 * Puts settings over one another, the last ones first: those of an application, then those that a
 * chart changes. The levels are merged, a list is replaced whole, and a key left `undefined`
 * changes nothing. Nothing is checked here, and nothing given is modified.
 *
 * @param layers Settings, from the most general to the most precise.
 */
export function mergeOptions(...layers: (ChartOptions | undefined)[]): ChartOptions {
  return layers.reduce<Record<string, unknown>>((merged, layer) => mergeInto(merged, layer), {})
}

/**
 * Puts one level over another.
 *
 * @param below Settings covered.
 * @param above Settings that cover them.
 */
function mergeInto(below: Record<string, unknown>, above: unknown): Record<string, unknown> {
  if (!isRecord(above)) return below
  const merged = { ...below }
  for (const [key, value] of Object.entries(above)) {
    if (value === undefined) continue
    const under = merged[key]
    merged[key] = isRecord(value) ? mergeInto(isRecord(under) ? under : {}, value) : value
  }
  return merged
}
