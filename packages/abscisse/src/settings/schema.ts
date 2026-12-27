/**
 * The settings of a chart: for each key of `ChartOptions`, its default and what it accepts. The
 * type of the schema follows the contract: a key added there without its rule does not compile.
 */

import type { ChartOptions, Reference, Size } from '../contracts/options'
import { PALETTE } from './colors'
import { layoutRule, markRule, readBand, readTarget } from './marks'
import {
  choice,
  color,
  flag,
  isRecord,
  list,
  named,
  number,
  orNull,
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
export type SettledOptions = Settled<ChartOptions>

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
    color: value.color === undefined ? '' : color('').read(value.color, `${path}.color`),
  }
}

/**
 * A color, or `''` for that of the theme.
 */
const orEmpty: Rule<string> = {
  fallback: '',
  read: (value, path) => (value === '' ? '' : color('').read(value, path)),
}

/**
 * Rules of an axis.
 *
 * @param grid Whether its lines cross the drawing by default.
 */
const axis = (grid: boolean) => ({
  title: text(''),
  min: orNull(number(0)),
  max: orNull(number(0)),
  zero: flag(false),
  scale: choice('linear', ['linear', 'log']),
  grid: flag(grid),
  labels: {
    overflow: choice('auto', ['auto', 'thin', 'rotate', 'wrap', 'truncate']),
    maxSize: number(90, 0),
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
  size: number(height, 1),
  bold: flag(bold),
  color: orEmpty,
})

/**
 * Most marks of a drawing: beyond, they are no longer told apart, and slow the page.
 */
export const MOST_MARKS = 5000

const SCHEMA: Schema<ChartOptions> = {
  size,
  interactive: flag(true),
  colors: list([...PALETTE], (value, path) => color('#000000').read(value, path)),
  colorsByName: named((value, path) => color('#000000').read(value, path)),
  line: {
    width: number(2, 0),
    curve: choice('straight', ['straight', 'smooth', 'step']),
    points: choice('none', ['none', 'all']),
  },
  bar: { maxWidth: number(40, 1), radius: number(1, 0) },
  histogram: { classes: whole(20, 1), empty: choice('zero', ['zero', 'omit']) },
  pie: {
    hole: number(0, 0, 0.95),
    center: choice('total', ['none', 'total', 'title', 'both']),
    labels: choice('outside', ['outside', 'inside', 'none']),
    content: list(['name', 'share'], (value, path) =>
      choice('name', ['name', 'value', 'share']).read(value, path),
    ),
    others: { share: number(0.02, 0, 1), count: whole(8) },
    depth: whole(0),
  },
  ranks: {
    top: whole(0),
    bend: number(0.5, 0, 1),
    names: choice('both', ['both', 'end']),
    gap: flag(false),
    width: number(3, 0),
    fade: flag(true),
  },
  flows: {
    gap: number(0, 0),
    bend: number(0.7, 0, 1),
    outline: number(1, 0),
    opacity: number(0.45, 0, 1),
    nodeGap: number(18, 0),
    nodeWidth: number(12, 1),
  },
  funnel: {
    joined: flag(true),
    shares: choice('both', ['both', 'first', 'previous', 'none']),
  },
  gauge: {
    min: number(0),
    max: orNull(number(0)),
    sweep: number(270, 90, 360),
    shape: choice('arc', ['arc', 'needle']),
    width: number(0, 0, 0.95),
    round: flag(false),
    ticks: flag(false),
    bands: list([], readBand),
    targets: list([], readTarget),
    value: flag(true),
  },
  units: {
    mark: markRule,
    layout: layoutRule,
    count: choice('value', ['value', 'share']),
    each: number(0, 0),
    most: whole(400, 1, MOST_MARKS),
    total: whole(100, 1, MOST_MARKS),
    whole: number(0, 0),
    columns: whole(0),
    fill: choice('auto', ['auto', 'down', 'up', 'right']),
    sweep: number(0, 0, 360),
    hole: orNull(number(0, 0, 0.9)),
    rows: whole(0),
    turn: number(0, -360, 360),
    neck: number(0.28, 0.02, 1),
    tube: number(0.4, 0, 0.95),
    across: whole(0),
    names: flag(true),
    gap: number(0.15, 0, 0.9),
  },
  heat: {
    layout: choice('grid', ['grid', 'calendar']),
    shape: choice('square', ['square', 'circle', 'diamond', 'hexagon']),
    scale: choice('auto', ['auto', 'one', 'two']),
    middle: number(0),
    color: orEmpty,
    under: orEmpty,
    steps: whole(0, 0, 12),
    stretch: flag(false),
    min: orNull(number(0)),
    max: orNull(number(0)),
    gap: number(2, 0),
    radius: number(2, 0),
  },
  area: choice('auto', ['auto', true, false]),
  areaOpacity: number(0.25, 0, 1),
  legible: number(50, 0),
  absent: choice('cut', ['cut', 'zero', 'join', 'dashed']),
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
  legend: { place: choice('top', ['top', 'right', 'bottom', 'none']), single: flag(false) },
  tooltip: {
    trigger: choice('group', ['group', 'mark', 'none']),
    place: choice('pointer', ['pointer', 'beside', 'over']),
    values: choice('all', ['all', 'pointed']),
    order: choice('series', ['series', 'value']),
    tone: choice('dark', ['dark', 'surface']),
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
export function settleOptions(options: ChartOptions | undefined): SettledOptions {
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
