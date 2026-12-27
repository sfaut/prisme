/**
 * The examples of the gauge: one figure on a dial, by an arc or by a needle, then rings.
 */

import type { ChartOptions, ChartSpec, Rows } from 'abscisse'

import type { Example } from './example'

const LOAD: Rows = [{ load: 67 }]
const LOADED: ChartSpec = { kind: 'gauge', y: [{ field: 'load', label: 'Processor' }] }

const BANDS: NonNullable<ChartOptions['gauge']>['zones'] = [
  { from: 0, to: 60, color: '#8dbf48', label: 'Calm' },
  { from: 60, to: 85, color: '#f3d457', label: 'Busy' },
  { from: 85, to: 100, color: '#db5654', label: 'Overloaded' },
]

const GOALS: Rows = [
  ['Novels', 82],
  ['Comics', 64],
  ['Records', 47],
  ['Board games', 91],
].map(([shelf, reached]) => ({ shelf: shelf ?? null, reached: reached ?? null }))
const SHELVES: ChartSpec = {
  kind: 'gauge',
  x: { field: 'shelf' },
  y: [{ field: 'reached', label: 'Goal reached' }],
}

/**
 * The examples, in the order of the page.
 */
export const GAUGE: Example[] = [
  {
    title: 'One figure',
    text: 'The arc goes from the lowest value of the dial to the figure. Without bounds given, the dial ends at the next round number.',
    data: LOAD,
    spec: LOADED,
    options: { gauge: { max: 100 } },
  },
  {
    title: 'Half circle, zones and target',
    text: 'The arc takes the color of the zone that holds the figure; a line marks the value to reach.',
    data: LOAD,
    spec: LOADED,
    options: {
      gauge: {
        max: 100,
        sweep: 180,
        rounded: true,
        zones: BANDS,
        targets: [{ at: 75, label: 'Limit' }],
      },
    },
  },
  {
    title: 'Needle',
    text: 'The zones fill the dial, whose values are written around it.',
    data: LOAD,
    spec: LOADED,
    options: { gauge: { max: 100, sweep: 240, shape: 'needle', ticks: true, zones: BANDS } },
  },
  {
    title: 'Around zero',
    text: 'The arc starts at zero when the dial goes below it.',
    data: [{ margin: -12.5 }],
    spec: { kind: 'gauge', y: [{ field: 'margin', label: 'Margin' }] },
    options: { gauge: { min: -40, max: 40, ticks: true, sweep: 240 } },
  },
  {
    title: 'Radial bars',
    text: 'One ring per value of X, all on one dial. The names stand in the quarter left empty.',
    data: GOALS,
    spec: SHELVES,
    options: { gauge: { max: 100, targets: [{ at: 75, label: 'Goal' }] } },
  },
  {
    title: 'Whole circles',
    text: 'Thinner rings with rounded ends. Without an empty quarter, the names go to the legend.',
    data: GOALS,
    spec: SHELVES,
    options: {
      gauge: { max: 100, sweep: 360, thickness: 0.5, rounded: true },
      legend: { place: 'right' },
    },
  },
  {
    title: 'Several measures',
    text: 'Without X, one ring per measure.',
    data: [{ read: 420, written: 180, kept: 610 }],
    spec: {
      kind: 'gauge',
      y: [
        { field: 'read', label: 'Read' },
        { field: 'written', label: 'Written' },
        { field: 'kept', label: 'In memory' },
      ],
    },
    options: { gauge: { sweep: 180 } },
  },
]
