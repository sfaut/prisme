/**
 * The examples of pies and donuts.
 */

import type { ChartSpec } from 'abscisse'

import type { Example } from './example'

/**
 * Products of a shop, by shelf, with what each one sells.
 */
const SHELVES: Record<string, Record<string, number>> = {
  Books: { Novels: 50, Essays: 26, Comics: 25, Atlases: 19, Poetry: 8 },
  Games: { Boards: 42, Cards: 27, Puzzles: 23 },
  Films: { Documentaries: 39, Classics: 20, Shorts: 6 },
  Music: { Records: 45, Scores: 24 },
  Stationery: { Notebooks: 27, Pens: 14, Inks: 13 },
}

/**
 * Size of each country, against France.
 */
const COUNTRIES = { France: 1, Belgium: 0.72, Germany: 0.64 }

/**
 * The sales, one row per country, shelf and product.
 */
const SALES = Object.entries(COUNTRIES).flatMap(([country, size], rank) =>
  Object.entries(SHELVES).flatMap(([shelf, products], place) =>
    Object.entries(products).map(([product, amount], index) => {
      const own = 1 + (((rank * 7 + place * 5 + index * 3) % 9) - 4) / 14
      return { country, shelf, product, amount: Math.round(amount * size * own * 100) }
    }),
  ),
)

/**
 * Visits by browser: a few large slices, then many small ones.
 */
const VISITS = Object.entries({
  Chrome: 6410,
  Safari: 1880,
  Edge: 530,
  Firefox: 270,
  Opera: 210,
  'Samsung Internet': 190,
  'UC Browser': 90,
  Brave: 80,
  Vivaldi: 60,
  'QQ Browser': 50,
  Yandex: 40,
  Whale: 30,
}).map(([browser, visits]) => ({ browser, visits }))

const Y: ChartSpec['y'] = [{ field: 'amount', compute: 'sum', label: 'Sales' }]
const BY_SHELF: ChartSpec = { kind: 'pie', x: { field: 'shelf' }, y: Y }
const TWO: ChartSpec = { ...BY_SHELF, x: { field: 'country' }, levels: [{ field: 'shelf' }] }
const THREE: ChartSpec = { ...TWO, levels: [{ field: 'shelf' }, { field: 'product' }] }

/**
 * The examples, in the order of the page.
 */
export const PIE: Example[] = [
  {
    title: 'Pie',
    text: 'The greatest slice first, clockwise from the top. The names beside the slices take the place of the legend.',
    data: SALES,
    spec: BY_SHELF,
  },
  {
    title: 'Donut',
    text: 'The same kind with a hole, which shows the total, the name of the figure, or both.',
    data: SALES,
    spec: BY_SHELF,
    options: { pie: { hole: 0.6, center: 'both' } },
  },
  {
    title: 'Others',
    text: 'The slices under 2%, and those beyond the eighth, are gathered in gray. Click the gray slice to open it, the center to go back.',
    data: VISITS,
    spec: { kind: 'pie', x: { field: 'browser' }, y: [{ field: 'visits' }] },
    options: { pie: { hole: 0.5 } },
  },
  {
    title: 'Two levels',
    text: 'One ring per level, the shelves in shades of their country. Click a country to zoom in on it.',
    data: SALES,
    spec: TWO,
    options: { pie: { hole: 0.45 } },
  },
  {
    title: 'Three levels',
    text: 'Country, shelf, product. The labels move apart, never one over another.',
    data: SALES,
    spec: THREE,
  },
  {
    title: 'Three levels, two shown',
    text: 'The products wait for a click on a shelf.',
    data: SALES,
    spec: THREE,
    options: { pie: { hole: 0.3, maxLevels: 2, labelContent: ['name', 'value'] } },
  },
  {
    title: 'Labels inside',
    text: 'Flat, along the ring or along the radius, where the slice can hold them. The legend is back.',
    data: SALES,
    spec: { ...TWO, x: { field: 'shelf' }, levels: [{ field: 'product' }] },
    options: { pie: { labels: 'inside', labelContent: ['name'] }, legend: { place: 'right' } },
  },
  {
    title: 'Many small slices',
    text: 'Both thresholds off: the slices past the 24 colors are gathered all the same.',
    data: Array.from({ length: 50 }, (_, index) => ({
      town: `Town ${index + 1}`,
      amount: Math.round(4000 / (index + 3)),
    })),
    spec: { kind: 'pie', x: { field: 'town' }, y: [{ field: 'amount' }] },
    options: { pie: { others: { minShare: 0, maxSlices: 'all' } } },
  },
  {
    title: 'A negative value',
    text: 'No slice can show it: a message takes the place of the chart, which would be wrong.',
    data: [
      { shelf: 'Books', result: 120 },
      { shelf: 'Games', result: -35 },
    ],
    spec: { kind: 'pie', x: { field: 'shelf' }, y: [{ field: 'result' }] },
  },
]
