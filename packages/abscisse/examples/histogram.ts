/**
 * The examples of the histogram: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

/**
 * Baskets of a shop, always the same: most of them small, a few very large, and a second bump
 * around 90 euros. Some have no amount.
 */
const BASKETS: Rows = (() => {
  let state = 7
  const random = () => (state = (state * 16_807) % 2_147_483_647) / 2_147_483_647
  // The mean of several draws gathers around its middle.
  const around = (middle: number, spread: number) =>
    middle + spread * (random() + random() + random() + random() - 2)
  return Array.from({ length: 2000 }, (_, index) => {
    const web = random() < 0.45
    const amount = web ? around(88, 28) : Math.abs(around(30, 26))
    const large = random() < 0.01 ? 120 + random() * 280 : amount
    return {
      amount: index % 150 === 0 ? null : Math.round(large * 100) / 100,
      channel: web ? 'Web' : 'Shop',
      items: 1 + Math.floor(random() * random() * 9),
    }
  })
})()

const COUNT = [{ field: 'amount', compute: 'count', label: 'Baskets' }]
const BY_AMOUNT: ChartSpec = { kind: 'histogram', x: { field: 'amount' }, y: COUNT }

/**
 * The examples, in the order of the page.
 */
export const HISTOGRAM: Example[] = [
  {
    title: 'Twenty classes at most, without a setting',
    text: 'The width of the classes is round, 1, 2 or 5 followed by zeros. The rows without a number are counted under the chart.',
    data: BASKETS,
    spec: BY_AMOUNT,
  },
  {
    title: 'Between two bounds',
    text: 'The largest baskets hid the others: the classes stop at 150, and the rows beyond are counted.',
    data: BASKETS,
    spec: { ...BY_AMOUNT, x: { field: 'amount', bins: { width: 5, min: 0, max: 150 } } },
    options: { axes: { x: { title: 'Amount of the basket, in euros' } } },
  },
  {
    title: 'One color per channel',
    text: 'The series stand on one another: two bumps, two channels.',
    data: BASKETS,
    spec: {
      ...BY_AMOUNT,
      x: { field: 'amount', bins: { width: 10, min: 0, max: 150 } },
      series: { field: 'channel' },
    },
    options: { references: [{ axis: 'x', at: 60, label: 'Free delivery' }] },
  },
  {
    title: 'Without the empty classes',
    text: 'The classes stand side by side, each one with its bounds: nothing shows that some are missing.',
    data: BASKETS,
    spec: { ...BY_AMOUNT, x: { field: 'amount', bins: { width: 50, empty: 'omit' } } },
    options: { valueLabels: { show: 'all' } },
  },
  {
    title: 'Whole numbers',
    text: 'A class is never narrower than 1 between whole numbers.',
    data: BASKETS,
    spec: { kind: 'histogram', x: { field: 'items' }, y: [{ field: 'items', compute: 'count' }] },
  },
  {
    title: 'An average by class',
    text: 'Any computation goes by class: here the average number of items by amount.',
    data: BASKETS,
    spec: {
      kind: 'histogram',
      x: { field: 'amount', bins: { count: 6, min: 0, max: 150 } },
      y: [{ field: 'items', compute: 'avg', label: 'Items' }],
    },
  },
]
