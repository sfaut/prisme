/**
 * The examples: what each one shows, its JSON, and its data. A kind of chart gets its examples in
 * the change that draws it.
 */

import type { ChartOptions, ChartSpec, Columns, Rows } from 'abscisse'

/**
 * An example.
 */
export interface Example {
  title: string
  text: string
  data: Rows | Columns
  spec: ChartSpec
  options?: ChartOptions
}

const COUNTRIES = ['France', 'Belgium', 'Spain', 'Italy']

/**
 * Sales of two years, always the same: one to three a day, dated to the minute.
 */
export const SALES: Rows = Array.from({ length: 1400 }, (_, sale) => {
  const minutes = Math.floor((sale * 731 * 1440) / 1400) + ((sale * 7919) % 600)
  const date = new Date(Date.UTC(2025, 0, 4) + minutes * 60_000)
  const country = COUNTRIES[(sale * 7 + Math.floor(sale / 5)) % 4] ?? ''
  const season = 1 + 0.4 * Math.sin((minutes / 525_600) * 2 * Math.PI)
  const amount = Math.round(
    (20 + ((sale * 137) % 90)) * season * (1 + COUNTRIES.indexOf(country) / 5),
  )
  return { sold_at: date.toISOString().slice(0, 16), country, amount }
})

const BY_MONTH: ChartSpec = {
  kind: 'lines',
  x: { field: 'sold_at', step: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
}

/**
 * The examples, in the order of the page.
 */
export const EXAMPLES: Example[] = [
  {
    title: 'Rows already computed',
    text: 'One object per row, as most servers answer. Without "compute", the values are drawn as they are.',
    data: [
      { month: '2026-01', country: 'France', amount: 4155 },
      { month: '2026-01', country: 'Belgium', amount: 2914 },
      { month: '2026-02', country: 'France', amount: 5073 },
      { month: '2026-02', country: 'Belgium', amount: 1717 },
      { month: '2026-03', country: 'France', amount: 4620 },
      { month: '2026-03', country: 'Belgium', amount: 3105 },
    ],
    spec: {
      kind: 'lines',
      x: { field: 'month', type: 'date' },
      y: [{ field: 'amount' }],
      series: { field: 'country' },
    },
  },
  {
    title: 'Columns, with a value missing',
    text: 'One list per column. A line is cut where it has no value, and a point left alone stays visible.',
    data: {
      week: ['W01', 'W02', 'W03', 'W04', 'W05', 'W06'],
      returns: [12, 18, null, 9, null, 14],
    },
    spec: { kind: 'lines', x: { field: 'week' }, y: [{ field: 'returns' }] },
  },
  {
    title: 'Raw sales, added up by month',
    text: '1,400 sales over two years. "step" and "compute" group and add them; both ends are months not covered whole.',
    data: SALES,
    spec: BY_MONTH,
  },
  {
    title: 'Slices of 10 days',
    text: 'The same sales, by slices of one length, counted from the same origin as time_bucket in DuckDB.',
    data: SALES,
    spec: {
      ...BY_MONTH,
      x: { field: 'sold_at', step: { every: 10, unit: 'day' } },
      series: undefined,
    } as ChartSpec,
    options: { colors: ['#0d9488'], line: { width: 1.5 } },
  },
  {
    title: 'Hours of the day, all days together',
    text: '"part" takes the place of "step": the average sale of each hour.',
    data: SALES,
    spec: {
      kind: 'lines',
      x: { field: 'sold_at', part: 'hour' },
      y: [{ field: 'amount', compute: 'avg' }],
    },
    options: { axes: { y: { min: 0 } } },
  },
  {
    title: 'A row without a date',
    text: 'What the chart leaves out is written under it, and follows it into an export.',
    data: [
      { sold_at: '2026-01-04', amount: 40 },
      { sold_at: '2026-02-11', amount: 55 },
      { sold_at: null, amount: 12 },
      { sold_at: '2026-03-09', amount: 35 },
    ],
    spec: {
      kind: 'lines',
      x: { field: 'sold_at', step: 'month' },
      y: [{ field: 'amount', compute: 'sum' }],
    },
  },
  {
    title: 'A setting misspelled',
    text: 'Never a wrong chart in silence: the message names the setting, and those that exist.',
    data: [{ month: '2026-01', amount: 1 }],
    spec: { kind: 'lines', x: { field: 'month' }, y: [{ field: 'amount' }] },
    options: { line: { widht: 3 } } as ChartOptions,
  },
]
