/**
 * Check of what a chart draws (`ChartSpec`): the keys, their values, and those that a kind needs.
 * The result is a copy, which the application can no longer change behind the chart.
 */

import type { Bins, ChartSpec, Dimension, Interval, Measure } from '../contracts/spec'
import { readInstant } from '../dates/instant'
import { PERIODS } from '../dates/intervals'
import { PARTS } from '../dates/parts'
import { ChartError, type MessageCode } from '../messages'
import type { FormRule } from './marks'
import {
  above,
  choice,
  isRecord,
  list,
  missing,
  number,
  raise,
  record,
  type RecordRule,
  type Refuse,
  refused,
  rule,
  text,
  whole,
} from './rules'

type Kind = ChartSpec['kind']

/**
 * Kinds of charts.
 */
const KINDS: readonly Kind[] = [
  'line',
  'bar',
  'pie',
  'histogram',
  'ranking',
  'sankey',
  'radar',
  'funnel',
  'gauge',
  'unit',
  'heatmap',
]

/**
 * Kinds that draw one figure, and the error of those given several.
 */
const ONE_FIGURE: Partial<Record<Kind, MessageCode>> = {
  pie: 'pie-one-figure',
  sankey: 'sankey-one-figure',
  ranking: 'ranking-one-figure',
  funnel: 'funnel-one-figure',
  unit: 'unit-one-figure',
  heatmap: 'heatmap-one-figure',
}

/**
 * Kinds without series, and the error of those given one.
 */
const NO_SERIES: Partial<Record<Kind, MessageCode>> = {
  gauge: 'gauge-series',
  funnel: 'funnel-series',
  pie: 'pie-series',
}

/**
 * Rule of the name of a column.
 */
const field = rule<string>(
  '',
  'the name of a column',
  (value) => typeof value === 'string' && value !== '',
  { minLength: 1 },
)

/**
 * Rule of the text of a date.
 */
const date = rule<string>(
  '',
  'a date, "2026-01-31" for example',
  (value) => typeof value === 'string' && readInstant(value) !== null,
  { pattern: String.raw`^\d{4}(-\d\d(-\d\d([T ]\d\d:\d\d.*)?)?)?$` },
)

const interval = record<Interval>(
  '{ every: 10, unit: "minute" }',
  { every: whole(1, 1), unit: choice('month', PERIODS), origin: date },
  ['every', 'unit'],
)

const named = choice('month', PERIODS)

/**
 * Rule of a period, or of an interval of several.
 */
const period: FormRule<NonNullable<Dimension['period']>> = {
  fallback: 'month',
  expected: `${named.expected}, or ${interval.expected}`,
  forms: [interval],
  read(value, path, refuse = raise) {
    if (isRecord(value)) return interval.read(value, path, refuse)
    return named.read(value, path, () => refuse(refused(path, value, this.expected), path))
  },
}

const keys: RecordRule<Dimension>['keys'] = {
  field,
  period,
  part: choice('month', PARTS),
  extent: record('{ from: "2026-01-12", to: "2026-12-20" }', { from: date, to: date }),
  bins: record<Bins>('{ count: 20 }', {
    width: above(1),
    count: whole(20, 1),
    min: number(0),
    max: number(0),
    empty: choice('zero', ['zero', 'omit']),
  }),
  type: choice('text', ['number', 'date', 'text']),
  label: text(''),
}

const plain = record<Dimension>('{ field: "month" }', keys, ['field'])

/**
 * Rule of a column that groups, whose dates are cut in one way.
 */
const dimension: RecordRule<Dimension> = {
  ...plain,
  read(value, path, refuse = raise) {
    if (isRecord(value) && value.period !== undefined && value.part !== undefined) {
      refuse(new ChartError('period-and-part', { path }), path)
    }
    return plain.read(value, path, refuse)
  },
}

const measure = record<Measure>(
  '{ field: "amount" }',
  { field, compute: text(''), label: text('') },
  ['field'],
)

const several = list([], measure, 'one measure at least, [{ field: "amount" }]')

/**
 * Rule of the measures, one at least.
 */
const measures: typeof several = {
  ...several,
  limits: { minItems: 1 },
  read(value, path, refuse = raise) {
    const none = Array.isArray(value) && value.length === 0
    if (none) refuse(refused(path, value, several.expected), path)
    return several.read(value, path, refuse)
  },
}

/**
 * Rules of what a chart draws.
 */
export const SPEC = record<ChartSpec>(
  '{ kind: "line", x: { field: "month" }, y: [{ field: "amount" }] }',
  {
    kind: choice('line', KINDS),
    x: dimension,
    y: measures,
    series: dimension,
    seriesOrder: list([], text('')),
    levels: list([], dimension),
    stack: choice('value', ['value', 'share']),
    direction: choice('vertical', ['vertical', 'horizontal']),
    sort: choice('data', ['data', 'value']),
    best: choice('highest', ['highest', 'lowest']),
  },
  ['kind', 'y'],
)

/**
 * Checks what a chart draws, and copies it.
 *
 * @param spec What to draw.
 * @param refuse Receives the errors, which name the key at fault. Default: throws the first one.
 */
export function completeSpec(spec: unknown, refuse: Refuse = raise): ChartSpec {
  const path = 'spec'
  if (spec === undefined) refuse(missing(path, SPEC.expected), path)
  const settled = SPEC.read(spec ?? {}, path, spec === undefined ? () => {} : refuse)
  // What a kind asks for depends on it: without a known one, there is nothing more to say.
  if (!isRecord(spec) || !KINDS.includes(spec.kind as Kind)) return settled
  checkKind(settled, refuse)
  // Bins touch: several series can only stand on one another.
  const stacked = settled.series !== undefined || settled.y.length > 1
  if (settled.kind === 'histogram' && stacked) settled.stack ??= 'value'
  return settled
}

/**
 * Checks what a kind needs, and what it has no use for.
 *
 * @param spec What to draw, its keys checked one by one.
 * @param refuse Receives the errors.
 */
function checkKind({ kind, x, y, series, levels = [] }: ChartSpec, refuse: Refuse): void {
  const without =
    kind === 'ranking' || kind === 'gauge' || (kind === 'unit' && series !== undefined)
  if (!without && x === undefined) refuse(missing('spec.x', plain.expected), 'spec.x')
  const one = ONE_FIGURE[kind]
  if (one !== undefined && y.length > 1) refuse(new ChartError(one, { count: y.length }), 'spec.y')
  if (kind === 'gauge' && x !== undefined && y.length > 1) {
    refuse(new ChartError('gauge-rings', { count: y.length }), 'spec.y')
  }
  const none = NO_SERIES[kind]
  if (none !== undefined && series !== undefined) refuse(new ChartError(none), 'spec.series')
  if ((kind === 'sankey' || kind === 'ranking') && series === undefined) {
    refuse(missing('spec.series', '{ field: "country" }'), 'spec.series')
  }
  const along = kind === 'line' || kind === 'bar' || kind === 'histogram'
  const elsewhere = [
    ...(along ? [] : [[x, 'spec.x'] as const]),
    [series, 'spec.series'] as const,
    ...levels.map((level, index) => [level, `spec.levels[${index}]`] as const),
  ]
  for (const [group, path] of elsewhere) {
    if (group?.bins !== undefined) refuse(new ChartError('bins-elsewhere'), `${path}.bins`)
  }
}
