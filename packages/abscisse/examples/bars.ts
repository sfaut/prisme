/**
 * The examples of the bars: what each one shows, its JSON, and its data.
 */

import type { ChartSpec, Columns } from 'abscisse'

import { type Example, SALES } from './example'

const BY_QUARTER: ChartSpec = {
  kind: 'bar',
  x: { field: 'sold_at', period: 'quarter' },
  y: [{ field: 'amount', compute: 'sum' }],
  series: { field: 'country' },
}

/**
 * Shops, in no order.
 */
const SHOPS: Columns = {
  shop: [
    'Lille Grand-Place',
    'Paris Saint-Germain-des-Prés',
    'Nantes Île Feydeau',
    'Bordeaux Sainte-Catherine',
    'Lyon Part-Dieu',
    'Strasbourg Petite France',
    'Marseille Vieux-Port',
  ],
  amount: [190, 420, 205, 350, 310, 240, 280],
}
const BY_SHOP: ChartSpec = { kind: 'bar', x: { field: 'shop' }, y: [{ field: 'amount' }] }

/**
 * What comes in and what goes out, month by month.
 */
const CASH: Columns = {
  month: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'],
  sales: [120, 135, 90, 160, 175, 150],
  subsidies: [30, 0, 45, 0, 20, 0],
  wages: [-80, -80, -85, -85, -90, -90],
  purchases: [-45, -70, -20, -60, -35, -75],
}

/**
 * Products, far too many for a chart.
 */
const PRODUCTS: Columns = {
  product: Array.from({ length: 120 }, (_, index) => `P${String(index + 1).padStart(3, '0')}`),
  stock: Array.from({ length: 120 }, (_, index) => 20 + ((index * 37) % 180)),
}

/**
 * Orders by channel, whose sizes go from ten to several hundred thousand.
 */
const ORDERS = [
  { channel: 'Web', orders: 480_000 },
  { channel: 'Shops', orders: 61_000 },
  { channel: 'Phone', orders: 3_900 },
  { channel: 'Fairs', orders: 240 },
  { channel: 'Post', orders: 12 },
]

/**
 * The examples, in the order of the page.
 */
export const BARS: Example[] = [
  {
    title: 'Side by side, by quarter',
    text: 'The last quarter stops on 5 January: its bars are narrower, as they only cover a few days.',
    data: SALES,
    spec: BY_QUARTER,
  },
  {
    title: 'The same, first and last quarters as the others',
    text: 'With edges: "full", every bar has the same width, and the chart says that they are incomplete.',
    data: SALES,
    spec: BY_QUARTER,
    options: { edges: 'full' },
  },
  {
    title: 'Stacked, by month',
    text: 'The height is the total. A line of the background parts the countries.',
    data: SALES,
    spec: {
      ...BY_QUARTER,
      x: { field: 'sold_at', period: 'month' },
      stack: 'value',
    },
    options: { axes: { y: { title: 'Sales, in euros' } } },
  },
  {
    title: 'Stacked in %',
    text: 'The share of each country, quarter by quarter.',
    data: SALES,
    spec: { ...BY_QUARTER, stack: 'share' },
  },
  {
    title: 'Horizontal, the greatest first',
    text: 'direction: "horizontal", sort: "value". Long names have the room they need.',
    data: SHOPS,
    spec: { ...BY_SHOP, direction: 'horizontal', sort: 'value' },
  },
  {
    title: 'The same, vertical',
    text: 'Names too long for their bar are cut. They can be turned, or put on several lines.',
    data: SHOPS,
    spec: { ...BY_SHOP, sort: 'value' },
  },
  {
    title: 'Below 0',
    text: 'Bars go down from 0, which keeps its line.',
    data: {
      month: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'],
      result: [25, -15, 30, 15, 70, -15],
    },
    spec: { kind: 'bar', x: { field: 'month' }, y: [{ field: 'result' }] },
  },
  {
    title: 'Stacked on both sides of 0',
    text: 'Four measures: what comes in goes up, what goes out goes down.',
    data: CASH,
    spec: {
      kind: 'bar',
      x: { field: 'month' },
      y: [{ field: 'sales' }, { field: 'subsidies' }, { field: 'wages' }, { field: 'purchases' }],
      stack: 'value',
    },
  },
  {
    title: 'Horizontal, stacked in %',
    text: 'Each quarter, with its year.',
    data: SALES,
    spec: { ...BY_QUARTER, direction: 'horizontal', stack: 'share' },
  },
  {
    title: 'Horizontal, side by side, below 0',
    text: 'Two measures, each with its color.',
    data: CASH,
    spec: {
      kind: 'bar',
      x: { field: 'month' },
      y: [{ field: 'sales' }, { field: 'wages' }],
      direction: 'horizontal',
    },
    options: { axes: { y: { title: 'Thousands of euros' } } },
  },
  {
    title: 'By day, over two years',
    text: '731 days. A day without a sale keeps its room.',
    data: SALES,
    spec: {
      kind: 'bar',
      x: { field: 'sold_at', period: 'day' },
      y: [{ field: 'amount', compute: 'sum' }],
    },
  },
  {
    title: 'By weekday',
    text: 'A part of the dates, all years together: the chart says which dates it adds up.',
    data: SALES,
    spec: {
      kind: 'bar',
      x: { field: 'sold_at', part: 'day-of-week' },
      y: [{ field: 'amount', compute: 'sum' }],
    },
  },
  {
    title: 'Too many categories',
    text: 'Beyond 50, the chart says that it is hard to read. legible sets the number.',
    data: PRODUCTS,
    spec: { kind: 'bar', x: { field: 'product' }, y: [{ field: 'stock' }] },
  },
  {
    title: 'Bounds given',
    text: 'Bars start at 0, unless a bound says otherwise: here from 180 to 450.',
    data: SHOPS,
    spec: BY_SHOP,
    options: { axes: { y: { min: 180, max: 450 } } },
  },
  {
    title: 'Logarithmic axis',
    text: 'From 12 to 480,000: every bar is read. They start at the power of ten under the smallest figure.',
    data: ORDERS,
    spec: { kind: 'bar', x: { field: 'channel' }, y: [{ field: 'orders' }], sort: 'value' },
    options: { axes: { y: { scale: 'log' } }, valueLabels: { show: 'all' } },
  },
  {
    title: 'Logarithmic axis, horizontal',
    text: 'The same figures, along the width.',
    data: ORDERS,
    spec: {
      kind: 'bar',
      x: { field: 'channel' },
      y: [{ field: 'orders' }],
      direction: 'horizontal',
      sort: 'value',
    },
    options: { axes: { y: { scale: 'log' } }, valueLabels: { show: 'all' } },
  },
  {
    title: 'Settings of the bars',
    text: 'Narrower, with round corners.',
    data: SHOPS,
    spec: BY_SHOP,
    options: {
      bar: { maxWidth: 16, cornerRadius: 4 },
      colors: ['#885eb1'],
      axes: { x: { labels: { overflow: 'wrap' } } },
    },
  },
]
