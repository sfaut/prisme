/**
 * The examples of the units: one mark for one thing, or for a number of them, in several
 * arrangements and with several marks. A waffle is the grid of squares.
 */

import type { ChartOptions, ChartSpec, Rows } from 'abscisse'

import { type Example, TWO_YEARS } from './example'

const rowsOf = (values: Record<string, number>, name: string, figure: string): Rows =>
  Object.entries(values).map(([key, value]) => ({ [name]: key, [figure]: value }))

/**
 * An assembly that exists nowhere.
 */
const SEATS = rowsOf(
  { Left: 74, Greens: 41, Center: 98, Liberals: 57, Right: 86, Independents: 21 },
  'group',
  'seats',
)
const ASSEMBLY: ChartSpec = { kind: 'unit', x: { field: 'group' }, y: [{ field: 'seats' }] }

const VISITS = rowsOf({ Train: 46, Car: 31, Bicycle: 15, 'On foot': 8 }, 'way', 'people')
const WAYS: ChartSpec = { kind: 'unit', x: { field: 'way' }, y: [{ field: 'people' }] }

const STEPS = rowsOf(
  { Visits: 9600, Baskets: 4100, Orders: 1700, 'Second orders': 600 },
  'step',
  'people',
)
const PIPE: ChartSpec = { kind: 'unit', x: { field: 'step' }, y: [{ field: 'people' }] }

const WAFFLE: ChartOptions = { unit: { shape: 'square', by: 'share', gap: 0.12 } }

/**
 * A cup, drawn for this page in a box of 24 by 24.
 */
const CUP = {
  path: 'M3 5H18V8H19A3.5 3.5 0 0 1 19 15H17.6A7 7 0 0 1 13 19H8A5 5 0 0 1 3 14ZM18 10V13H19A1.5 1.5 0 0 0 19 10Z',
  viewBox: [0, 0, 24, 24],
}

/**
 * An image written in its own address, as a page does with a file: a leaf.
 */
const LEAF = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#2f7d4f" d="M21 3C9 3 3 9 3 16c0 2 .6 3.6 1 4.5C7 13 12 10 16 9c-4 2-8 6-10 12 9 1 15-5 15-18Z"/></svg>',
)}`

/**
 * The examples, in the order of the page.
 */
export const UNITS: Example[] = [
  {
    title: 'Assembly',
    text: 'One seat per member, in a half circle: each group takes a sector, from the left.',
    data: SEATS,
    spec: ASSEMBLY,
    options: { unit: { layout: 'half-circle' } },
  },
  {
    title: 'Circle',
    text: 'The same seats all around.',
    data: SEATS,
    spec: ASSEMBLY,
    options: { unit: { layout: 'circle' }, legend: { place: 'right' } },
  },
  {
    title: 'Groups',
    text: 'One round group per value, its name and its figure under it.',
    data: SEATS,
    spec: ASSEMBLY,
    options: { unit: { layout: 'groups' }, legend: { place: 'none' } },
  },
  {
    title: 'Columns of people',
    text: 'Bars that can be counted, drawn here with the shape "person".',
    data: VISITS,
    spec: WAYS,
    options: { unit: { layout: 'columns', shape: 'person', gap: 0.05 }, legend: { place: 'none' } },
  },
  {
    title: 'Funnel',
    text: 'Beyond 400 marks, each one stands for a round number, written under the drawing.',
    data: STEPS,
    spec: PIPE,
    options: { unit: { layout: 'funnel' }, legend: { place: 'right' } },
  },
  {
    title: 'Inside a heart, made of hearts',
    text: 'Any outline can be the arrangement, the mark, or both.',
    data: VISITS,
    spec: WAYS,
    options: {
      unit: { layout: 'heart', shape: 'heart', perMark: 0.5 },
      legend: { place: 'right' },
    },
  },
  {
    title: 'Inside a house',
    text: 'The parts can go up, down or to the right.',
    data: SEATS,
    spec: ASSEMBLY,
    options: { unit: { layout: 'house', shape: 'square', fill: 'up' }, legend: { place: 'right' } },
  },
  {
    title: 'A mark of your own',
    text: 'The path of an SVG and its box.',
    data: VISITS,
    spec: WAYS,
    options: { unit: { shape: CUP, marksPerRow: 20, gap: 0.08 } },
  },
  {
    title: 'An image as a mark',
    text: 'The address of an image, or a file written as a data: address. It takes the color of its part, unless "tinted" is false.',
    data: VISITS,
    spec: WAYS,
    options: { unit: { shape: { image: LEAF }, marksPerRow: 20, gap: 0.08 } },
  },
]

/**
 * Names of the outlines, each one a mark and an arrangement.
 */
const OUTLINES = [
  'triangle',
  'diamond',
  'hexagon',
  'star',
  'heart',
  'drop',
  'house',
  'person',
  'tree',
  'bolt',
] as const

/**
 * Every mark, then every arrangement, one small chart each.
 */
export const FORMS: Record<string, { name: string; options: ChartOptions }[]> = {
  Shapes: (['circle', 'square', ...OUTLINES] as const).map((shape) => ({
    name: shape,
    options: { unit: { shape, by: 'share', marks: 25, marksPerRow: 5, gap: 0.1 } },
  })),
  Arrangements: (
    ['grid', 'circle', 'half-circle', 'groups', 'columns', 'funnel', ...OUTLINES] as const
  ).map((layout) => ({ name: layout, options: { unit: { layout, by: 'share', marks: 200 } } })),
}

/**
 * What the small charts draw.
 */
export const FORM = { data: VISITS, spec: WAYS }

/**
 * The waffles, in the order of the page.
 */
export const WAFFLES: Example[] = [
  {
    title: 'Waffle',
    text: 'A hundred squares share a whole, by the greatest remainders: the total is exact.',
    data: VISITS,
    spec: WAYS,
    options: { ...WAFFLE, legend: { place: 'right' } },
  },
  {
    title: 'Part of a whole',
    text: 'With "whole", what is missing stays gray.',
    data: [{ way: 'Subscribers', people: 6300 }],
    spec: WAYS,
    options: { unit: { ...WAFFLE.unit, whole: 10000, fill: 'up' }, legend: { place: 'right' } },
  },
  {
    title: 'One waffle per quarter',
    text: 'Dates on X and a series: one waffle per period, each one a hundred squares, so that the shares compare.',
    data: TWO_YEARS,
    spec: {
      kind: 'unit',
      x: { field: 'sold_at', period: 'quarter' },
      y: [{ field: 'amount', compute: 'sum' }],
      series: { field: 'country' },
    },
    options: WAFFLE,
  },
  {
    title: 'One waffle per year, in values',
    text: 'A square stands for the same amount everywhere: a better year has more of them.',
    data: TWO_YEARS,
    spec: {
      kind: 'unit',
      x: { field: 'sold_at', period: 'year' },
      y: [{ field: 'amount', compute: 'sum' }],
      series: { field: 'country' },
    },
    options: { unit: { shape: 'square', gap: 0.12, marksPerRow: 20, fill: 'up' } },
  },
]
