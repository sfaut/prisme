/**
 * The examples of the radar: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

/**
 * Marks out of 100 of two shops, on six points of their visitors.
 */
const MARKS: Rows = Object.entries({
  Welcome: [82, 64],
  Choice: [58, 88],
  Prices: [71, 75],
  Advice: [90, 52],
  Tidiness: [66, 79],
  Waiting: [47, 69],
}).flatMap(([point, marks]) =>
  marks.map((mark, shop) => ({ point, shop: ['Lyon', 'Lille'][shop] ?? '', mark })),
)

const SPEC: ChartSpec = {
  kind: 'radar',
  x: { field: 'point' },
  y: [{ field: 'mark' }],
  series: { field: 'shop' },
}

/**
 * The examples, in the order of the page.
 */
export const RADAR: Example[] = [
  {
    title: 'Two outlines',
    text: 'One spoke per value of X, from the top and clockwise; the center is 0.',
    data: MARKS,
    spec: SPEC,
    options: { axes: { y: { max: 100 } } },
  },
  {
    title: 'A value without data',
    text: 'The outline is cut where a figure is missing, and is no longer filled.',
    data: MARKS.map((row) =>
      row.shop === 'Lille' && row.point === 'Prices' ? { ...row, mark: null } : row,
    ),
    spec: SPEC,
    options: { axes: { y: { max: 100 } }, radar: { points: 'all' } },
  },
]
