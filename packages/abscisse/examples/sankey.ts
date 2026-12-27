/**
 * The examples of the Sankey: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

/**
 * Orders of a shop: where they come from, the country, and how they end.
 */
const ORDERS: Rows = [
  ['Website', 'France', 2600],
  ['Website', 'Belgium', 1500],
  ['Website', 'Germany', 1240],
  ['Shop', 'France', 1610],
  ['Shop', 'Belgium', 880],
  ['Shop', 'Germany', 300],
  ['France', 'Delivered', 3900],
  ['France', 'Returned', 310],
  ['Belgium', 'Delivered', 2210],
  ['Belgium', 'Returned', 170],
  ['Germany', 'Delivered', 1290],
  ['Germany', 'Returned', 250],
].map(([from, to, orders]) => ({ from: from ?? null, to: to ?? null, orders: orders ?? null }))

/**
 * Steps of a visit, some of which are skipped.
 */
const VISITS: Rows = [
  ['Search', 'Home', 420],
  ['Search', 'Product', 910],
  ['Newsletter', 'Product', 260],
  ['Newsletter', 'Home', 140],
  ['Social networks', 'Home', 180],
  ['Social networks', 'Product', 90],
  ['Home', 'Product', 480],
  ['Home', 'Left', 260],
  ['Product', 'Basket', 610],
  ['Product', 'Left', 1130],
  ['Basket', 'Payment', 390],
  ['Basket', 'Left', 220],
  ['Payment', 'Order', 352],
  ['Payment', 'Left', 38],
].map(([from, to, visits]) => ({ from: from ?? null, to: to ?? null, visits: visits ?? null }))

const BY_COUNTRY: ChartSpec = {
  kind: 'sankey',
  x: { field: 'from' },
  y: [{ field: 'orders' }],
  series: { field: 'to' },
}
const BY_STEP: ChartSpec = { ...BY_COUNTRY, y: [{ field: 'visits' }] }

/**
 * The examples, in the order of the page.
 */
export const SANKEY: Example[] = [
  {
    title: 'Orders, from the channel to the delivery',
    text: 'One row per flow. The widest flows are drawn first, and a thin line of the background tells which one passes over the other.',
    data: ORDERS,
    spec: BY_COUNTRY,
  },
  {
    title: 'The same, a gap between the flows and the figures written',
    text: 'The gap lengthens the nodes: the thickness of the flows still follows the values.',
    data: ORDERS,
    spec: BY_COUNTRY,
    options: { sankey: { gap: 5, bend: 0.35, opacity: 0.6 }, valueLabels: { show: 'all' } },
  },
  {
    title: 'Steps of a visit',
    text: 'A flow can skip columns. The keyboard follows the flows with left and right.',
    data: VISITS,
    spec: BY_STEP,
  },
  {
    title: 'A loop',
    text: 'The chart names it, in place of a drawing that would be wrong.',
    data: [
      { from: 'Paris', to: 'Lyon', visits: 12 },
      { from: 'Lyon', to: 'Marseille', visits: 8 },
      { from: 'Marseille', to: 'Paris', visits: 5 },
    ],
    spec: BY_STEP,
  },
]
