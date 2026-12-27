/**
 * The examples of the funnel: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

/**
 * Visitors of a shop left at each step of a sale.
 */
const VISITORS: Rows = [
  ['Visits', 18_400],
  ['Baskets', 7300],
  ['Orders', 4100],
  ['Payments', 3650],
  ['Second orders', 940],
].map(([step, visitors]) => ({ step: step ?? null, visitors: visitors ?? null }))

const SPEC: ChartSpec = { kind: 'funnel', x: { field: 'step' }, y: [{ field: 'visitors' }] }

/**
 * The examples, in the order of the page.
 */
export const FUNNEL: Example[] = [
  {
    title: 'From one step to the next',
    text: 'The width follows the figure. On the right, the share of the first step; between two steps, that of the one before.',
    data: VISITORS,
    spec: SPEC,
  },
  {
    title: 'To the right',
    text: 'The same steps from left to right, by the direction.',
    data: VISITORS,
    spec: { ...SPEC, direction: 'horizontal' },
  },
  {
    title: 'Bars alone',
    text: 'The steps apart, with the share of the first one.',
    data: VISITORS,
    spec: SPEC,
    options: { funnel: { joined: false, shares: 'first' } },
  },
]
