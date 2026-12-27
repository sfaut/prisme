/**
 * First step of a chart: what it draws becomes a question to its provider, checked against what
 * the provider can do. A computation it does not announce is an error, never another figure.
 */

import type { DataSource, DataQuery } from '../contracts/data'
import type { ChartSpec, Dimension } from '../contracts/spec'
import { ChartError } from '../messages'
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
 * Completes what a histogram leaves out: the classes of its numbers, those of the settings. It has
 * none without a computation, its figures being those of classes already made.
 *
 * @param spec What to draw.
 * @param options Settings.
 */
export function withClasses(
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
 * Checks a question against what a provider can do.
 *
 * @param query Question.
 * @param capabilities What the provider announces.
 * @throws ChartError On what the provider cannot do, or a computation left out.
 */
export function checkQuestion(query: DataQuery, capabilities: DataSource['capabilities']): void {
  const without = query.measures.find(({ compute }) => compute === undefined)
  const { computes } = capabilities
  for (const { compute } of query.measures) {
    if (compute === undefined) continue
    if (without !== undefined) throw new ChartError('compute-some', { field: without.field })
    if (!computes.includes(compute)) {
      throw new ChartError('compute-unknown', { compute, known: computes.join(', ') })
    }
  }
  for (const group of query.groups) {
    const asked = groupingOf(group)
    if (asked === null) continue
    if (without !== undefined) throw new ChartError('group-without-compute', { group: asked })
    if (!canGroup(group, capabilities)) throw new ChartError('group-unknown', { group: asked })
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
 * Whether a provider can group so.
 *
 * @param group Group.
 * @param capabilities What the provider announces.
 */
function canGroup({ period, part }: Dimension, capabilities: DataSource['capabilities']): boolean {
  if (typeof period === 'string') return capabilities.periods.includes(period)
  if (period !== undefined) return capabilities.intervals === true
  if (part !== undefined) return capabilities.parts?.includes(part) === true
  return capabilities.bins === true
}
