/**
 * The examples of what surrounds the figures: tooltip, guides, fixed lines, legend, values.
 */

import type { ChartSpec } from 'abscisse'

import { type Example, SALES } from './example'

const BY_MONTH: ChartSpec = {
  kind: 'line',
  x: { field: 'sold_at', period: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
}
const BY_QUARTER: ChartSpec = {
  ...BY_MONTH,
  kind: 'bar',
  x: { field: 'sold_at', period: 'quarter' },
}
const ALL: ChartSpec = {
  kind: 'line',
  x: { field: 'sold_at', period: 'month' },
  y: [{ field: 'amount', compute: 'sum' }],
}

/**
 * The sales of 2025 and 2026, without the few days of 2027.
 */
const WHOLE = SALES.filter(({ sold_at }) => String(sold_at) < '2027')

/**
 * Sales of 60 towns: more names than a legend can hold.
 */
const TOWNS = Array.from({ length: 60 * 6 }, (_, index) => ({
  month: `2026-0${(index % 6) + 1}`,
  town: `Town ${Math.floor(index / 6) + 1}`,
  amount: 40 + ((index * 7919) % 160),
}))

/**
 * The examples, in the order of the page.
 */
export const AROUND: Example[] = [
  {
    title: 'Title and subtitle',
    text: 'Above the legend, at the left by default. Too long for a line, they go on the next one.',
    data: SALES,
    spec: BY_MONTH,
    options: {
      title: { text: 'Sales by country' },
      subtitle: { text: 'Amounts by month, from January 2025' },
    },
  },
  {
    title: 'Title and subtitle, each with its settings',
    text: 'Side, size, weight and color. They follow the chart into an export.',
    data: SALES,
    spec: { ...BY_QUARTER, stack: 'value' },
    options: {
      title: { text: 'Sales by country', align: 'center', fontSize: 20, bold: false },
      subtitle: { text: 'Amounts by quarter', align: 'center', fontSize: 12, color: '#427fd3' },
      legend: { place: 'bottom' },
    },
  },
  {
    title: 'Tooltip: total and shares',
    text: 'Point the chart, or reach it with the Tab key: the arrows move from month to month, up and down from country to country, Escape leaves.',
    data: SALES,
    spec: BY_MONTH,
    options: { tooltip: { total: true, shares: true } },
  },
  {
    title: 'Tooltip: the greatest value first, in the colors of the page',
    text: 'The band under the pointer is the guide of the bars.',
    data: SALES,
    spec: { ...BY_QUARTER, stack: 'value' },
    options: { tooltip: { sort: 'value', background: 'page', opacity: 1 } },
  },
  {
    title: 'Tooltip: the mark alone',
    text: 'trigger: "mark" answers on a bar, and tells its series alone.',
    data: SALES,
    spec: BY_QUARTER,
    options: { tooltip: { trigger: 'mark' } },
  },
  {
    title: 'Guides, with their values on the axes',
    text: 'Dashed on X and on Y.',
    data: SALES,
    spec: BY_MONTH,
    options: {
      guides: { x: { line: 'dashed', label: true }, y: { line: 'dashed', label: true } },
    },
  },
  {
    title: 'Fixed lines',
    text: 'Two targets and a date, each with its name. The axis makes room for them.',
    data: SALES,
    spec: ALL,
    options: {
      references: [
        { axis: 'y', at: 7500, label: 'Target', color: '#6d9632' },
        { axis: 'y', at: 3200, label: 'Threshold', color: '#db5654' },
        { axis: 'x', at: '2026-02-14', label: 'New shop' },
      ],
    },
  },
  {
    title: 'Fixed lines on horizontal bars',
    text: 'The one at 90,000 lies beyond the bound given: the chart tells it.',
    data: SALES,
    spec: {
      kind: 'bar',
      x: { field: 'country' },
      y: [{ field: 'amount', compute: 'sum' }],
      direction: 'horizontal',
      sort: 'value',
    },
    options: {
      axes: { y: { max: 45000 } },
      valueLabels: { show: 'all' },
      references: [
        { axis: 'y', at: 25000, label: 'Target' },
        { axis: 'y', at: 90000, label: 'Dream' },
      ],
    },
  },
  {
    title: 'Values on every bar',
    text: 'A value that would cover another one is left out.',
    data: SALES,
    spec: BY_QUARTER,
    options: { valueLabels: { show: 'all' } },
  },
  {
    title: 'Values inside a stack',
    text: 'Light or dark after the color of the bar, and left out when the bar cannot hold them.',
    data: SALES,
    spec: { ...BY_QUARTER, stack: 'share' },
    options: { valueLabels: { show: 'all' }, legend: { place: 'bottom' } },
  },
  {
    title: 'The lowest and the highest values',
    text: 'The lowest is written under its point.',
    data: WHOLE,
    spec: BY_MONTH,
    options: { valueLabels: { show: 'extremes' }, legend: { place: 'right' } },
  },
  {
    title: 'The last values',
    text: 'One per line, at its end.',
    data: WHOLE,
    spec: BY_MONTH,
    options: { valueLabels: { show: 'last' } },
  },
  {
    title: 'More names than the legend can hold',
    text: 'The legend takes less than a third of the height, and counts the names left out. The tooltip tells 24 of them, the one pointed included.',
    data: TOWNS,
    spec: {
      kind: 'line',
      x: { field: 'month', type: 'date' },
      y: [{ field: 'amount' }],
      series: { field: 'town' },
    },
  },
  {
    title: 'A plain drawing',
    text: 'interactive: false, for a report: nothing follows the pointer.',
    data: SALES,
    spec: BY_QUARTER,
    options: { interactive: false },
  },
]
