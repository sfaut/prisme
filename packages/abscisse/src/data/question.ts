/**
 * First step of a chart: what it draws becomes a question to its source, checked against what
 * the source can do. A computation it does not announce is an error, never another figure.
 */

import type { DataSource, DataQuery } from '../contracts/data'
import type { ChartSpec, Dimension } from '../contracts/spec'
import { ChartError } from '../messages'
import { raise, type Refuse } from '../settings/rules'
import type { CompleteOptions } from '../settings/schema'

/**
 * The question of a chart: the groups, X then the levels then the series, and the measures.
 *
 * @param spec What to draw.
 */
export function questionOf(spec: ChartSpec): DataQuery {
  const groups = [spec.x, ...(spec.levels ?? []), spec.series]
  return {
    groups: groups.filter((group) => group !== undefined),
    measures: spec.y,
  }
}

/**
 * Completes what a histogram leaves out: the bins of its numbers, those of the settings. It has
 * none without a computation, its figures being those of bins already made.
 *
 * @param spec What to draw.
 * @param options Settings.
 */
export function withBins(
  spec: ChartSpec,
  { histogram }: Pick<CompleteOptions, 'histogram'>,
): ChartSpec {
  const { kind, x, y } = spec
  const made = y.every(({ compute }) => compute === undefined)
  if (kind !== 'histogram' || made || x === undefined) return spec
  if (x.period !== undefined || x.part !== undefined) return spec
  const { count: count, empty } = histogram
  const size = x.bins?.width === undefined ? { count } : {}
  return { ...spec, x: { ...x, bins: { ...size, empty, ...x.bins } } }
}

/**
 * Checks the question of a chart against what its source can do: what the source cannot do, or a
 * computation left out.
 *
 * @param spec What to draw.
 * @param capabilities What the source announces.
 * @param refuse Receives the errors. Default: throws the first one.
 */
export function checkQuestion(
  { x, y, levels = [], series }: ChartSpec,
  capabilities: DataSource['capabilities'],
  refuse: Refuse = raise,
): void {
  const { computes } = capabilities
  const without = y.findIndex(({ compute }) => compute === undefined)
  const plain = y[without]
  if (plain !== undefined && y.some(({ compute }) => compute !== undefined)) {
    refuse(new ChartError('compute-some', { field: plain.field }), `spec.y[${without}].compute`)
  }
  y.forEach(({ compute }, index) => {
    if (compute === undefined || computes.includes(compute)) return
    const error = new ChartError('compute-unknown', { compute, known: computes.join(', ') })
    refuse(error, `spec.y[${index}].compute`)
  })
  const groups: [Dimension | undefined, string][] = [
    [x, 'spec.x'],
    ...levels.map((level, index): [Dimension, string] => [level, `spec.levels[${index}]`]),
    [series, 'spec.series'],
  ]
  for (const [group, path] of groups) {
    const asked = group === undefined ? null : groupingOf(group)
    if (group === undefined || asked === null) continue
    if (plain !== undefined) refuse(new ChartError('group-without-compute', { group: asked }), path)
    else if (!canGroup(group, capabilities)) {
      refuse(new ChartError('group-unknown', { group: asked }), path)
    }
  }
}

/**
 * Names how a group cuts the values of its column, `null` when it takes them as they are.
 *
 * @param group Group.
 */
function groupingOf({ period, part, bins }: Dimension): string | null {
  if (typeof period === 'string') return `period "${period}"`
  if (period !== undefined) return `period of ${period.every} ${period.unit}`
  if (part !== undefined) return `part "${part}"`
  return bins === undefined ? null : 'bins'
}

/**
 * Whether a source can group so.
 *
 * @param group Group.
 * @param capabilities What the source announces.
 */
function canGroup({ period, part }: Dimension, capabilities: DataSource['capabilities']): boolean {
  if (typeof period === 'string') return capabilities.periods.includes(period)
  if (period !== undefined) return capabilities.intervals === true
  if (part !== undefined) return capabilities.parts?.includes(part) === true
  return capabilities.bins === true
}
