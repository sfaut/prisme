/**
 * The examples of the ranking: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

/**
 * Sales of a shop by product.
 */
const SALES: Rows = [
  ['Novels', 32771],
  ['Records', 26779],
  ['Board games', 25181],
  ['Documentaries', 22151],
  ['Comics', 17883],
  ['Essays', 17809],
  ['Notebooks', 16644],
  ['Cards', 15012],
  ['Pens', 14466],
  ['Atlases', 13954],
  ['Puzzles', 12874],
  ['Classics', 12075],
].map(([product, sales]) => ({ product: product ?? null, sales: sales ?? null }))

/**
 * Products of each year, the best sold first.
 */
const YEARS: Record<string, string[]> = {
  2022: ['Novels', 'Records', 'Board games', 'Notebooks', 'Cards', 'Essays', 'Pens', 'Atlases'],
  2023: ['Records', 'Novels', 'Board games', 'Cards', 'Notebooks', 'Pens', 'Essays', 'Atlases'],
  2024: ['Records', 'Board games', 'Novels', 'Cards', 'Atlases', 'Notebooks', 'Essays', 'Pens'],
  2025: ['Board games', 'Records', 'Cards', 'Novels', 'Atlases', 'Essays', 'Notebooks', 'Pens'],
  2026: ['Board games', 'Cards', 'Records', 'Atlases', 'Novels', 'Notebooks', 'Essays', 'Pens'],
}
const BY_YEAR: Rows = Object.entries(YEARS).flatMap(([year, products]) =>
  products.map((product, place) => ({ year, product, sales: 9400 - 960 * place })),
)

const PODIUM: ChartSpec = {
  kind: 'ranking',
  y: [{ field: 'sales' }],
  series: { field: 'product' },
}
const OVER_TIME: ChartSpec = { ...PODIUM, x: { field: 'year' } }

/**
 * The examples, in the order of the page.
 */
export const RANKING: Example[] = [
  {
    title: 'Podium',
    text: 'Without a period: three steps, then the rest below. The height of a step says the rank; the value is written.',
    data: SALES,
    spec: PODIUM,
    options: { ranking: { difference: true } },
  },
  {
    title: 'Two first ones',
    text: 'Equal values share a rank, and the next one is third.',
    data: SALES.slice(0, 5).map((row, place) => (place === 1 ? { ...row, sales: 32771 } : row)),
    spec: PODIUM,
  },
  {
    title: 'Ranks year after year',
    text: 'With a period on X: who overtakes whom. The tooltip recalls the values, which the ranks hide.',
    data: BY_YEAR,
    spec: OVER_TIME,
  },
  {
    title: 'The five first ones',
    text: 'A product that leaves the ranks shown ends shortly after; one that comes back is joined by a dotted line.',
    data: BY_YEAR.map((row) =>
      row.product === 'Novels' && row.year === '2024' ? { ...row, sales: 100 } : row,
    ),
    spec: OVER_TIME,
    options: { ranking: { maxRanks: 5, bend: 0.8 } },
  },
]
