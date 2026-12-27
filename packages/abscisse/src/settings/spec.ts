/**
 * Check of what a chart draws (`ChartSpec`): the keys, their values, and those that a kind needs.
 * The result is a copy, which the application can no longer change behind the chart.
 */

import type { Bins, ChartSpec, Dimension, Measure, Interval } from '../contracts/spec'
import { PARTS } from '../dates/parts'
import { readInstant } from '../dates/instant'
import { PERIODS } from '../dates/intervals'
import { ChartError } from '../messages'
import {
  choice,
  isRecord,
  list,
  number,
  refused,
  refuseUnknown,
  type Rule,
  text,
  whole,
} from './rules'

/**
 * Kinds of charts.
 */
const KINDS = [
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
] as const

/**
 * Reads a key that may be left out.
 *
 * @param rule Rule of its value.
 * @param from Object that holds it.
 * @param key Name of the key.
 * @param path Name of the object.
 */
function optional<T, Key extends string>(
  rule: Pick<Rule<T>, 'read'>,
  from: Record<string, unknown>,
  key: Key,
  path: string,
): { [Name in Key]?: T } {
  const value = from[key]
  if (value === undefined) return {}
  return { [key]: rule.read(value, `${path}.${key}`) } as { [Name in Key]?: T }
}

/**
 * Checks that a value is an object, with known keys alone.
 *
 * @param value Value given.
 * @param known Its keys.
 * @param path Its name.
 * @param example What to write.
 */
function record(
  value: unknown,
  known: readonly string[],
  path: string,
  example: string,
): Record<string, unknown> {
  if (value === undefined) throw new ChartError('setting-missing', { path, expected: example })
  if (!isRecord(value)) throw refused(path, value, example)
  refuseUnknown(value, known, path)
  return value
}

/**
 * Name of a column.
 */
const field = {
  read(value: unknown, path: string): string {
    if (value === undefined) {
      throw new ChartError('setting-missing', { path, expected: 'the name of a column' })
    }
    if (typeof value !== 'string' || value === '')
      throw refused(path, value, 'the name of a column')
    return value
  },
}

/**
 * Text of a date.
 */
const date = {
  read(value: unknown, path: string): string {
    if (typeof value !== 'string' || readInstant(value) === null) {
      throw refused(path, value, 'a date, "2026-01-31" for example')
    }
    return value
  },
}

/**
 * A period, or an interval of several.
 */
const period = {
  read(value: unknown, path: string): NonNullable<Dimension['period']> {
    if (typeof value === 'string') return choice('month', PERIODS).read(value, path)
    const given = record(value, ['every', 'unit', 'origin'], path, '{ every: 10, unit: "minute" }')
    const interval: Interval = {
      every: whole(1, 1).read(given.every, `${path}.every`),
      unit: choice('month', PERIODS).read(given.unit, `${path}.unit`),
      ...optional(date, given, 'origin', path),
    }
    return interval
  },
}

const bins = {
  read(value: unknown, path: string): Bins {
    const given = record(value, ['width', 'count', 'min', 'max', 'empty'], path, '{ count: 20 }')
    const positive = {
      read(size: unknown, name: string): number {
        if (typeof size !== 'number' || !(size > 0) || size === Infinity) {
          throw refused(name, size, 'a number above 0')
        }
        return size
      },
    }
    return {
      ...optional(positive, given, 'width', path),
      ...optional(whole(20, 1), given, 'count', path),
      ...optional(number(0), given, 'min', path),
      ...optional(number(0), given, 'max', path),
      ...optional(choice('zero', ['zero', 'omit']), given, 'empty', path),
    }
  },
}

const extent = {
  read(value: unknown, path: string): NonNullable<Dimension['extent']> {
    const given = record(value, ['from', 'to'], path, '{ from: "2026-01-12", to: "2026-12-20" }')
    return { ...optional(date, given, 'from', path), ...optional(date, given, 'to', path) }
  },
}

const DIMENSION_KEYS = ['field', 'period', 'part', 'extent', 'bins', 'type', 'label']

const dimension = {
  read(value: unknown, path: string): Dimension {
    const given = record(value, DIMENSION_KEYS, path, '{ field: "month" }')
    if (given.period !== undefined && given.part !== undefined) {
      throw new ChartError('period-and-part', { path })
    }
    return {
      field: field.read(given.field, `${path}.field`),
      ...optional(period, given, 'period', path),
      ...optional(choice('month', PARTS), given, 'part', path),
      ...optional(extent, given, 'extent', path),
      ...optional(bins, given, 'bins', path),
      ...optional(choice('text', ['number', 'date', 'text']), given, 'type', path),
      ...optional(text(''), given, 'label', path),
    }
  },
}

/**
 * Reads a measure.
 *
 * @param value Measure given.
 * @param path Its name.
 */
function readMeasure(value: unknown, path: string): Measure {
  const given = record(value, ['field', 'compute', 'label'], path, '{ field: "amount" }')
  return {
    field: field.read(given.field, `${path}.field`),
    ...optional(text(''), given, 'compute', path),
    ...optional(text(''), given, 'label', path),
  }
}

/**
 * Checks what a chart draws, and copies it.
 *
 * @param spec What to draw.
 * @throws ChartError On an unknown key, a refused value, or a missing one, which it names.
 */
export function completeSpec(spec: unknown): ChartSpec {
  const path = 'spec'
  const example = '{ kind: "line", x: { field: "month" }, y: [{ field: "amount" }] }'
  const known = [
    'kind',
    'x',
    'y',
    'series',
    'seriesOrder',
    'levels',
    'stack',
    'direction',
    'sort',
    'best',
  ]
  const given = record(spec, known, path, example)
  const kind = choice('line', KINDS).read(given.kind, 'spec.kind')
  const y = list<Measure>([], readMeasure).read(given.y, 'spec.y')
  if (y.length === 0) throw refused('spec.y', y, 'one measure at least, [{ field: "amount" }]')
  const settled: ChartSpec = {
    kind,
    y,
    ...optional(dimension, given, 'x', path),
    ...optional(dimension, given, 'series', path),
    ...optional(list<string>([], text('').read), given, 'seriesOrder', path),
    ...optional(list<Dimension>([], dimension.read), given, 'levels', path),
    ...optional(choice('value', ['value', 'share']), given, 'stack', path),
    ...optional(choice('vertical', ['vertical', 'horizontal']), given, 'direction', path),
    ...optional(choice('data', ['data', 'value']), given, 'sort', path),
    ...optional(choice('highest', ['highest', 'lowest']), given, 'best', path),
  }
  const alone =
    kind === 'ranking' || kind === 'gauge' || (kind === 'unit' && settled.series !== undefined)
  if (!alone && settled.x === undefined) {
    throw new ChartError('setting-missing', { path: 'spec.x', expected: '{ field: "month" }' })
  }
  if (kind === 'pie' && y.length > 1) throw new ChartError('pie-one-figure', { count: y.length })
  if (kind === 'sankey' && y.length > 1)
    throw new ChartError('sankey-one-figure', { count: y.length })
  if (kind === 'ranking' && y.length > 1)
    throw new ChartError('ranking-one-figure', { count: y.length })
  if (kind === 'funnel' && y.length > 1)
    throw new ChartError('funnel-one-figure', { count: y.length })
  if (kind === 'unit' && y.length > 1) throw new ChartError('unit-one-figure', { count: y.length })
  if (kind === 'heatmap' && y.length > 1)
    throw new ChartError('heatmap-one-figure', { count: y.length })
  if (kind === 'gauge' && settled.x !== undefined && y.length > 1)
    throw new ChartError('gauge-rings', { count: y.length })
  if (kind === 'gauge' && settled.series !== undefined) throw new ChartError('gauge-series')
  if (kind === 'funnel' && settled.series !== undefined) throw new ChartError('funnel-series')
  if (kind === 'pie' && settled.series !== undefined) throw new ChartError('pie-series')
  const others = [settled.series, ...(settled.levels ?? [])]
  const along = kind === 'line' || kind === 'bar' || kind === 'histogram'
  if (others.some((group) => group?.bins !== undefined) || (settled.x?.bins && !along)) {
    throw new ChartError('bins-elsewhere')
  }
  if ((kind === 'sankey' || kind === 'ranking') && settled.series === undefined) {
    throw new ChartError('setting-missing', {
      path: 'spec.series',
      expected: '{ field: "country" }',
    })
  }
  // Bins touch: several series can only stand on one another.
  const several = settled.series !== undefined || y.length > 1
  if (kind === 'histogram' && several) settled.stack ??= 'value'
  return settled
}
