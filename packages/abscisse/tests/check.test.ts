// @vitest-environment node
/**
 * The check of a chart without drawing it: every error at once, with the setting at fault, and
 * without a page.
 */

import { describe, expect, it } from 'vitest'

import { type ChartInput, type ChartSpec, checkChart, dataSource } from '../src/index'
import { sales } from './helpers'

const SPEC: ChartSpec = {
  kind: 'bar',
  x: { field: 'country' },
  y: [{ field: 'amount', compute: 'sum' }],
}

/**
 * Errors of a chart, one text each.
 */
const errorsOf = async (chart: unknown) =>
  (await checkChart(chart as ChartInput)).map(({ path, text }) => `${path} | ${text}`)

describe('checkChart', () => {
  it('finds nothing in a right chart, with or without its data', async () => {
    expect(await checkChart({ spec: SPEC, data: sales })).toEqual([])
    expect(await checkChart({ spec: SPEC })).toEqual([])
  })

  it('gives every error of the settings at once', async () => {
    const spec = {
      kind: 'pie',
      x: { feild: 'country', period: 'months' },
      y: [{ field: 'amount' }, {}],
      series: 'shelf',
      sort: 'desc',
    }
    const options = { line: { width: -1, colour: 'red' }, colors: ['red', '#fff'], legend: 'top' }
    expect(await errorsOf({ spec, options, data: sales })).toMatchInlineSnapshot(`
      [
        "spec.x.feild | spec.x.feild is unknown: use field, period, part, extent, bins, type, label",
        "spec.x.field | spec.x.field is missing: give the name of a column",
        "spec.x.period | spec.x.period is "months": give "century", "decade", "year", "half-year", "quarter", "month", "week", "day", "hour", "minute", "second", "millisecond", "microsecond", or { every: 10, unit: "minute" }",
        "spec.y[1].field | spec.y[1].field is missing: give the name of a column",
        "spec.series | spec.series is "shelf": give { field: "month" }",
        "spec.sort | spec.sort is "desc": give "data", "value"",
        "spec.y | a pie draws one figure, 2 given: leave one in "y"",
        "spec.series | a pie has no series: give this column in "levels"",
        "options.colors[0] | options.colors[0] is "red": give a color, "#217bf4" or "var(--accent)" for example",
        "options.line.colour | options.line.colour is unknown: use width, curve, points, area, areaOpacity, missing",
        "options.line.width | options.line.width is -1: give a number of 0 or more",
        "options.legend | options.legend is "top": give an object",
      ]
    `)
  })

  it('says once what is wrong', async () => {
    expect(await errorsOf({})).toHaveLength(1)
    expect(await errorsOf({ spec: { kind: 'lines' } })).toMatchInlineSnapshot(`
      [
        "spec.kind | spec.kind is "lines": give "line", "bar", "pie", "histogram", "ranking", "sankey", "radar", "funnel", "gauge", "unit", "heatmap"",
        "spec.y | spec.y is missing: give one measure at least, [{ field: "amount" }]",
      ]
    `)
    expect(await errorsOf({ spec: { ...SPEC, x: 'country' } })).toHaveLength(1)
  })

  it('gives every column that the data do not have', async () => {
    const spec = { ...SPEC, y: [{ field: 'total', compute: 'sum' }], series: { field: 'shop' } }
    expect(await errorsOf({ spec, data: sales })).toMatchInlineSnapshot(`
      [
        "spec.y[0].field | no column "total": the rows have sold_at, country, shelf, amount",
        "spec.series.field | no column "shop": the rows have sold_at, country, shelf, amount",
      ]
    `)
  })

  it('reads the figures as a chart does', async () => {
    const plain = { ...SPEC, y: [{ field: 'amount' }] }
    expect(await errorsOf({ spec: plain, data: sales })).toMatchInlineSnapshot(`
      [
        "data | 7 values for "France": say what to compute, with compute: "sum" for example",
      ]
    `)
    const failing = { ...dataSource([]), read: () => Promise.reject(new Error('no answer')) }
    expect(await errorsOf({ spec: SPEC, data: failing })).toMatchInlineSnapshot(`
      [
        "data | the figures could not be read: no answer",
      ]
    `)
    const median = { ...SPEC, y: [{ field: 'amount', compute: 'median' }] }
    expect(await errorsOf({ spec: median, data: sales })).toMatchInlineSnapshot(`
      [
        "spec.y[0].compute | "median" is unknown: this source computes sum, avg, count, min, max",
      ]
    `)
  })

  it('writes its errors in the language of the application', async () => {
    const problems = await checkChart({
      spec: { ...SPEC, kind: 'lines' } as unknown as ChartSpec,
      describe: ({ code }) => (code === 'setting-type' ? 'valeur refusée' : undefined),
    })
    expect(problems).toMatchObject([
      {
        path: 'spec.kind',
        code: 'setting-type',
        text: 'valeur refusée',
        values: { given: '"lines"' },
      },
    ])
  })
})
