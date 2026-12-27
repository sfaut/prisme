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
 * Weeks, some without a value.
 */
const GAPS: Columns = {
  week: ['W01', 'W02', 'W03', 'W04', 'W05', 'W06', 'W07', 'W08'],
  returns: [12, 18, null, 9, null, 14, 16, 11],
}
const WEEKS: ChartSpec = { kind: 'lines', x: { field: 'week' }, y: [{ field: 'returns' }] }

/**
 * Categories with long names.
 */
const NAMES: Columns = {
  shop: [
    'Paris Saint-Germain-des-Prés',
    'Lyon Part-Dieu',
    'Marseille Vieux-Port',
    'Bordeaux Sainte-Catherine',
    'Lille Grand-Place',
    'Strasbourg Petite France',
    'Nantes Île Feydeau',
  ],
  amount: [420, 310, 280, 350, 190, 240, 205],
}

/**
 * Calls of two days, one every seven minutes.
 */
const CALLS: Rows = Array.from({ length: 411 }, (_, call) => ({
  at: new Date(Date.UTC(2026, 4, 30) + call * 420_000).toISOString().slice(0, 16),
  calls: 3 + Math.round(8 * Math.max(0, Math.sin(((call % 206) / 206) * Math.PI * 2 - 1.5))),
}))

/**
 * Measures of a sensor, one every ten seconds for a week or so, with one peak and one cut.
 */
const SENSOR: Columns = (() => {
  const start = Date.UTC(2026, 2, 2)
  const at: string[] = []
  const heat: (number | null)[] = []
  for (let index = 0; index < 60_000; index += 1) {
    at.push(new Date(start + index * 10_000).toISOString().slice(0, 19))
    const wave = 21 + 3 * Math.sin((index / 8640) * 2 * Math.PI) + ((index * 7919) % 97) / 97
    const cut = index > 30_000 && index < 33_000
    heat.push(cut ? null : index === 20_000 ? 41.5 : Math.round(wave * 100) / 100)
  }
  return { at, heat }
})()

/**
 * The examples, in the order of the page.
 */
export const EXAMPLES: Example[] = [
  {
    title: 'Sales by month, the year under them',
    text: '1,400 sales, added up by month and by country. They stop on 5 January 2027: this month is covered in part, hence its dashed line.',
    data: SALES,
    spec: BY_MONTH,
  },
  {
    title: 'The same, first and last months as the others',
    text: 'With edges: "full", the fall stays, and the chart says why under it.',
    data: SALES,
    spec: BY_MONTH,
    options: { edges: 'full' },
  },
  {
    title: 'Stacked, with every point',
    text: 'The top line is the total. Lines and points are drawn over every area.',
    data: SALES,
    spec: { ...BY_MONTH, stack: 'values' },
    options: { line: { points: 'all' }, axes: { y: { title: 'Sales, in euros' } } },
  },
  {
    title: 'Stacked in %, smooth',
    text: 'The share of each country, month by month.',
    data: SALES,
    spec: { ...BY_MONTH, stack: 'shares' },
    options: { line: { curve: 'smooth' }, areaOpacity: 0.5 },
  },
  {
    title: 'One line per year',
    text: 'The same column twice: its month on X, its year as the series. The dates taken together are written under the chart.',
    data: SALES,
    spec: {
      kind: 'lines',
      x: { field: 'sold_at', part: 'month' },
      y: [{ field: 'amount', compute: 'sum' }],
      series: { field: 'sold_at', step: 'year' },
    },
  },
  {
    title: 'By day, over two years',
    text: 'The dates written follow the room: days with their month, or months with their year.',
    data: SALES,
    spec: {
      kind: 'lines',
      x: { field: 'sold_at', step: 'day' },
      y: [{ field: 'amount', compute: 'sum' }],
    },
    options: { line: { width: 1 }, area: true, colors: ['#0d9488'] },
  },
  {
    title: 'Two days, by half-hour',
    text: 'A free slice, 30 minutes. The day is written under its hours.',
    data: CALLS,
    spec: {
      kind: 'lines',
      x: {
        field: 'at',
        step: { every: 30, unit: 'minute' },
      },
      y: [{ field: 'calls', compute: 'sum' }],
    },
  },
  {
    title: 'Dates as they come',
    text: 'Not grouped: each date stands where it falls, and a month without a reading takes its room.',
    data: [
      { read_at: '2026-01-03', level: 12 },
      { read_at: '2026-01-09', level: 15 },
      { read_at: '2026-01-11', level: 9 },
      { read_at: '2026-03-02', level: 21 },
      { read_at: '2026-03-20', level: 18 },
      { read_at: '2026-04-01', level: 24 },
    ],
    spec: { kind: 'lines', x: { field: 'read_at', type: 'date' }, y: [{ field: 'level' }] },
    options: { line: { points: 'all' } },
  },
  {
    title: 'Points without a value: cut',
    text: 'The line stops, and a point left alone stays visible. The other three choices follow.',
    data: GAPS,
    spec: WEEKS,
  },
  {
    title: 'Joined',
    text: 'absent: "join".',
    data: GAPS,
    spec: WEEKS,
    options: { absent: 'join' },
  },
  {
    title: 'Dashed',
    text: 'absent: "dashed".',
    data: GAPS,
    spec: WEEKS,
    options: { absent: 'dashed', line: { curve: 'smooth' } },
  },
  {
    title: 'At zero',
    text: 'absent: "zero".',
    data: GAPS,
    spec: WEEKS,
    options: { absent: 'zero' },
  },
  {
    title: 'Numbers on X, below 0, in steps',
    text: 'Each number stands at its place: 40 is far from 10.',
    data: {
      depth: [0, 1, 2, 5, 10, 40],
      heat: [12, 8, 3, -2, -5, -9],
    },
    spec: { kind: 'lines', x: { field: 'depth' }, y: [{ field: 'heat' }] },
    options: {
      area: true,
      line: { curve: 'step' },
      axes: { x: { title: 'Depth, in metres', grid: true } },
    },
  },
  {
    title: 'Logarithmic',
    text: 'From 3 to 2 million. The 0 has no place on such an axis: it is left out, and told.',
    data: {
      month: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'],
      visits: [3, 40, 0, 900, 52_000, 2_000_000],
    },
    spec: { kind: 'lines', x: { field: 'month' }, y: [{ field: 'visits' }] },
    options: { axes: { y: { scale: 'log' } } },
  },
  {
    title: 'Bounds given',
    text: 'Between 900 and 1,800: what lies beyond is cut at the edge, and counted.',
    data: SALES,
    spec: BY_MONTH,
    options: { axes: { y: { min: 900, max: 1800 } }, line: { curve: 'smooth' } },
  },
  {
    title: 'Long names, turned',
    text: 'overflow: "rotate". By default, they are cut.',
    data: NAMES,
    spec: { kind: 'lines', x: { field: 'shop' }, y: [{ field: 'amount' }] },
    options: { axes: { x: { labels: { overflow: 'rotate' } } } },
  },
  {
    title: 'Long names, on several lines',
    text: 'overflow: "wrap".',
    data: NAMES,
    spec: { kind: 'lines', x: { field: 'shop' }, y: [{ field: 'amount' }] },
    options: { axes: { x: { labels: { overflow: 'wrap' } } } },
  },
  {
    title: '60,000 points',
    text: 'One measure every ten seconds. The line is reduced to the pixels of the screen; the peak at 41.5, one point alone, is still there.',
    data: SENSOR,
    spec: { kind: 'lines', x: { field: 'at', type: 'date' }, y: [{ field: 'heat' }] },
    options: { line: { width: 1 } },
  },
  {
    title: 'A row without a date',
    text: 'What the chart leaves out is written under it, and follows it into an export.',
    data: [
      { sold_at: '2026-01-04', amount: 40 },
      { sold_at: '2026-02-11', amount: 55 },
      { sold_at: null, amount: 12 },
      { sold_at: '2026-03-30', amount: 35 },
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
