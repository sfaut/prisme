/**
 * From the choices of the user to what Abscisse draws.
 */

import type { ChartSpec, DatePart, Dimension, Period } from 'abscisse'

import { ROWS } from '../pivotSource'
import { type ChartKind, drawnAs } from '../settings/kinds'
import { type ChartValues, valueNamed } from '../settings/values'
import type { DataChoices } from './choices'
import { type Field, isDated, NONE, YEARS } from './fields'
import { type Grouping, isPart } from './grouping'

/**
 * Makes what to draw, `null` when the result lacks a column that the kind needs.
 *
 * @param kind Kind of the chart.
 * @param choices What the chart draws.
 * @param fields Columns of the result.
 * @param values Values of the settings.
 * @param period Period proposed for the dates.
 * @param rows Name of the number of rows.
 */
export function chartSpec(
  kind: ChartKind,
  choices: DataChoices,
  fields: Field[],
  values: ChartValues,
  period: Grouping,
  rows: string,
): ChartSpec | null {
  const { x, series, along, levels } = choices
  const text = (name: string) => String(valueNamed(name, values))
  const group = (name: string) => dimensionOf(name, choices, fields, period)
  const plain = (name: string): Dimension => {
    const dated = fields.some((field) => field.name === name && isDated(field))
    return { field: name, label: name, ...(dated ? { type: 'date' } : {}) }
  }
  const y = measuresOf(choices, rows)
  if (kind === 'gauge') {
    return { kind, y }
  }
  if (x === null) {
    return null
  }
  const order = values.seriesOrder
  const ordered = Array.isArray(order) && order.length > 0 ? { seriesOrder: order } : {}
  switch (kind) {
    case 'pie':
    case 'donut': {
      const sort = text('sort')
      return {
        kind: 'pie',
        x: group(x),
        y,
        ...(levels.length > 0 ? { levels: levels.map(plain) } : {}),
        ...(sort === 'auto' ? {} : { sort: sort as 'data' | 'value' }),
        // An order made by hand prevails over the sizes.
        ...ordered,
        ...('seriesOrder' in ordered ? { sort: 'data' } : {}),
      }
    }
    case 'funnel':
      return {
        kind,
        x: group(x),
        y,
        direction: text('direction') as 'vertical' | 'horizontal',
        ...(text('sort') === 'value' ? { sort: 'value' } : {}),
      }
    case 'sankey':
      return series === NONE ? null : { kind, x: plain(x), y, series: plain(series) }
    case 'ranking':
      return {
        kind,
        ...(along === NONE ? {} : { x: group(along) }),
        y,
        series: plain(x),
        best: text('best') as 'highest' | 'lowest',
      }
    case 'radial':
    case 'unit':
    case 'waffle':
      return {
        kind: drawnAs(kind),
        x: group(x),
        y,
        ...(series === NONE ? {} : { series: plain(series) }),
        ...(text('sort') === 'value' ? { sort: 'value' } : {}),
        ...ordered,
      }
    case 'calendar': {
      const own = { field: x, label: x }
      const days: Dimension =
        choices.compute === NONE ? { ...own, type: 'date' } : { ...own, period: 'day' }
      return { kind: drawnAs(kind), x: days, y }
    }
    default: {
      const stack = text('stack')
      const sort = text('sort')
      return {
        kind,
        x:
          kind === 'histogram'
            ? { field: x, label: x, ...(choices.compute === NONE ? {} : { bins: binsOf(values) }) }
            : group(x),
        y,
        ...(series === NONE
          ? {}
          : { series: series === YEARS ? { field: x, period: 'year' } : plain(series) }),
        ...((kind === 'line' || kind === 'bar') && stack !== 'none'
          ? { stack: stack as 'value' | 'share' }
          : {}),
        ...(kind === 'bar' ? { direction: text('direction') as 'vertical' | 'horizontal' } : {}),
        ...(kind === 'bar' && sort === 'value' ? { sort } : {}),
        ...ordered,
      }
    }
  }
}

/**
 * Figures to draw. The rows can only be counted: a chart that draws its values as they are leaves
 * them out, unless it has nothing else.
 *
 * @param choices What the chart draws.
 * @param rows Name of the number of rows.
 */
function measuresOf({ y, compute }: DataChoices, rows: string): ChartSpec['y'] {
  const count = { field: ROWS, compute: 'count', label: rows }
  if (compute === NONE) {
    const known = y.filter((name) => name !== ROWS)
    return known.length === 0 ? [count] : known.map((field) => ({ field, label: field }))
  }
  return y.map((field) => (field === ROWS ? count : { field, compute, label: field }))
}

/**
 * A group of the chart, its dates cut as chosen.
 *
 * @param name Column.
 * @param choices What the chart draws.
 * @param fields Columns of the result.
 * @param period Period proposed for the dates.
 */
function dimensionOf(
  name: string,
  { grouping, every }: DataChoices,
  fields: Field[],
  period: Grouping,
): Dimension {
  const own = { field: name, label: name }
  if (!fields.some((field) => field.name === name && isDated(field))) {
    return own
  }
  const settled = grouping === 'auto' ? period : grouping
  if (settled === 'none') {
    return { ...own, type: 'date' }
  }
  if (isPart(settled)) {
    return { ...own, part: settled.slice('part:'.length) as DatePart }
  }
  const unit = settled as Period
  return { ...own, period: grouping === 'auto' || every === 1 ? unit : { every, unit } }
}

/**
 * Bins of a histogram: what is chosen in the chart, the rest following the settings.
 *
 * @param values Values of the settings.
 */
function binsOf(values: ChartValues): NonNullable<Dimension['bins']> {
  return Object.fromEntries(
    ['width', 'min', 'max']
      .map((name) => [name, valueNamed(`bins.${name}`, values)] as const)
      .filter(([, value]) => value !== ''),
  )
}
