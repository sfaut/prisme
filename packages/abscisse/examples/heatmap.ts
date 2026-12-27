/**
 * The examples of the heatmap: two dimensions and a color, then the days of a calendar.
 */

import type { ChartSpec, Rows } from 'abscisse'

import { type Example, TWO_YEARS } from './example'

const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']

/**
 * Requests of a week by hour, always the same: busy in office hours.
 */
const REQUESTS: Rows = DAYS.flatMap((day, row) =>
  Array.from({ length: 24 }, (_, hour) => {
    const office = Math.exp(-((hour - 10) ** 2) / 14) + 0.8 * Math.exp(-((hour - 15) ** 2) / 10)
    const level = (row > 4 ? 0.25 : 1) * office + 0.08
    return { day, hour, requests: Math.round(900 * level + ((row * 31 + hour * 17) % 60)) }
  }),
)
const WEEK: ChartSpec = {
  kind: 'heatmap',
  x: { field: 'hour' },
  y: [{ field: 'requests' }],
  series: { field: 'day' },
}

/**
 * Gaps to the usual temperature, two of them unknown.
 */
const CITIES: Record<string, (number | null)[]> = {
  Lille: [-1.2, 0.4, 1.8, 2.1, 0.6, -0.8, 1.1, 2.6],
  Lyon: [0.3, 1.2, null, 2.9, 1.4, 0.2, 2.2, 3.1],
  Brest: [-2.1, -1.4, -0.3, 0.8, 0.1, -1.6, -0.4, 0.9],
  Nice: [0.8, 1.1, 1.6, null, 1.9, 1.2, 1.7, 2.4],
}
const GAPS: Rows = Object.entries(CITIES).flatMap(([city, gaps]) =>
  gaps.map((gap, index) => ({ city, year: String(2018 + index), gap })),
)
const CLIMATE: ChartSpec = {
  kind: 'heatmap',
  x: { field: 'year' },
  y: [{ field: 'gap' }],
  series: { field: 'city' },
}

/**
 * The examples, in the order of the page.
 */
export const HEATMAP: Example[] = [
  {
    title: 'Hours of the week',
    text: 'One column per hour, one row per day, in square cells. Under the pointer, a cell shows its figure on the scale.',
    data: REQUESTS,
    spec: WEEK,
  },
  {
    title: 'Two colors around zero',
    text: 'Figures on both sides of the middle take two colors, chosen far apart in the palette. The values are written, and a cell without data stays gray.',
    data: GAPS,
    spec: CLIMATE,
    options: { valueLabels: { show: 'all' } },
  },
  {
    title: 'Five steps',
    text: 'Fewer colors, easier to find on the scale. With "stretch", the cells fill the room.',
    data: REQUESTS,
    spec: WEEK,
    options: {
      heatmap: { shades: 5, color: '#6d9632', stretched: true },
      legend: { place: 'bottom' },
    },
  },
  {
    title: 'Honeycomb',
    text: 'Hexagons, one row in two shifted by half a cell.',
    data: REQUESTS,
    spec: WEEK,
    options: { heatmap: { shape: 'hexagon', color: '#e28631' }, legend: { place: 'right' } },
  },
  {
    title: 'Circles, month after month',
    text: 'Dates on X, grouped by the library: the sales of each country.',
    data: TWO_YEARS,
    spec: {
      kind: 'heatmap',
      x: { field: 'sold_at', period: 'month' },
      y: [{ field: 'amount', compute: 'sum' }],
      series: { field: 'country' },
    },
    options: { heatmap: { shape: 'circle', color: '#885eb1' } },
  },
  {
    title: 'Calendar',
    text: 'One square per day, one column per week, one block per year. The days without a sale stay gray.',
    data: TWO_YEARS.filter((_, index) => index % 9 !== 0),
    spec: {
      kind: 'heatmap',
      x: { field: 'sold_at', period: 'day' },
      y: [{ field: 'amount', compute: 'sum' }],
    },
    options: { heatmap: { layout: 'calendar', color: '#6d9632' } },
  },
]
