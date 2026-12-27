import { describe, expect, it } from 'vitest'

import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { checkQuestion, questionOf } from '../src/data/question'
import { dataSource, mergeOptions, DEFAULT_COLORS, completeOptions } from '../src/index'
import { completeSpec } from '../src/settings/spec'
import { freeze } from './helpers'

describe('options', () => {
  it('completes what is left out', () => {
    const settled = completeOptions({ line: { width: 3 } })
    expect(settled.line).toEqual({
      width: 3,
      curve: 'straight',
      points: 'none',
      area: 'auto',
      areaOpacity: 0.25,
      missing: 'cut',
    })
    expect(settled.tooltip.opacity).toBe(0.85)
    expect(settled.colors).toEqual(DEFAULT_COLORS)
    expect(settled.axes.y).toMatchObject({ grid: true, min: 'auto', max: 'auto' })
  })

  it('accepts its own result, and gives new objects', () => {
    const settled = completeOptions(undefined)
    expect(completeOptions(freeze(structuredClone(settled)))).toEqual(settled)
    settled.pie.labelContent.push('value')
    expect(completeOptions(undefined).pie.labelContent).toEqual(['name', 'share'])
  })

  it.each<[unknown, string]>([
    [{ line: { widht: 2 } }, 'options.line.widht is unknown: use width, curve, points'],
    [{ line: { width: '2' } }, 'options.line.width is "2": give a number of 0 or more'],
    [{ line: 2 }, 'options.line is 2: give an object'],
    [{ tooltip: { opacity: 85 } }, 'options.tooltip.opacity is 85: give a number from 0 to 1'],
    [
      { axes: { x: { labels: { overflow: 'hide' } } } },
      'options.axes.x.labels.overflow is "hide": give "auto", "thin", "rotate", "wrap", "truncate"',
    ],
    [{ size: { width: 100 } }, 'options.size is an object: give "container", or'],
    [{ colors: ['#123456', 'red'] }, 'options.colors[1] is "red": give a color'],
    [{ colorsByName: { France: 'red' } }, 'options.colorsByName["France"] is "red": give a color'],
    [{ colors: ['url(//evil)'] }, 'options.colors[0] is "url(//evil)": give a color'],
    [{ references: [{ axis: 'y' }] }, 'options.references[0].at is undefined'],
  ])('names the faulty setting: %j', (options, message) => {
    expect(() => completeOptions(options as ChartOptions)).toThrow(message)
  })

  it('puts the settings of a chart over those of the application', () => {
    const preferences = freeze<ChartOptions>({
      line: { width: 3, points: 'all' },
      colors: ['#111'],
    })
    const own = freeze<ChartOptions>({
      line: { points: 'none', curve: undefined },
      colors: ['#222'],
    })
    expect(mergeOptions(preferences, undefined, own)).toEqual({
      line: { width: 3, points: 'none' },
      colors: ['#222'],
    })
  })
})

const SPEC: ChartSpec = { kind: 'line', x: { field: 'month' }, y: [{ field: 'amount' }] }

describe('spec', () => {
  it('copies what is right', () => {
    const spec = freeze<ChartSpec>({
      ...SPEC,
      x: { field: 'at', period: { every: 10, unit: 'minute', origin: '2026-01-01' } },
      series: { field: 'country', label: 'Country' },
      seriesOrder: ['b', 'a'],
      stack: 'share',
    })
    expect(completeSpec(spec)).toEqual(spec)
    expect(completeSpec(spec)).not.toBe(spec)
  })

  it.each<[unknown, string]>([
    [undefined, 'spec is missing: give { kind: "line"'],
    ['{', 'spec is "{": give { kind: "line"'],
    [{ ...SPEC, kind: 'lines' }, 'spec.kind is "lines": give "line", "bar"'],
    [{ ...SPEC, x: undefined }, 'spec.x is missing'],
    [{ ...SPEC, y: [] }, 'spec.y is a list: give one measure at least'],
    [{ ...SPEC, y: [{}] }, 'spec.y[0].field is missing: give the name of a column'],
    [{ ...SPEC, serie: 'x' }, 'spec.serie is unknown: use kind, x, y, series'],
    [
      { ...SPEC, x: { field: 'at', period: 'months' } },
      'spec.x.period is "months": give "century"',
    ],
    [
      { ...SPEC, x: { field: 'at', period: { every: 0, unit: 'day' } } },
      'spec.x.period.every is 0: give a whole number of 1 or more',
    ],
    [{ ...SPEC, x: { field: 'at', period: 'day', part: 'month' } }, 'has both "period" and "part"'],
    [{ ...SPEC, x: { field: 'at', extent: { from: 'soon' } } }, 'spec.x.extent.from is "soon"'],
    [{ ...SPEC, kind: 'sankey' }, 'spec.series is missing'],
  ])('names what is wrong: %j', (spec, message) => {
    expect(() => completeSpec(spec)).toThrow(message)
  })
})

describe('question', () => {
  const { capabilities } = dataSource([])
  const check = (change: Partial<ChartSpec>) =>
    checkQuestion(questionOf({ ...SPEC, ...change }), capabilities)

  it('asks for the groups, X first, then the measures', () => {
    const series = { field: 'country' }
    expect(questionOf({ ...SPEC, series })).toEqual({ groups: [SPEC.x, series], measures: SPEC.y })
  })

  it.each<[Partial<ChartSpec>, string]>([
    [
      { x: { field: 'at', period: 'month' } },
      'period "month" given without a computation: say what to compute, with compute: "sum" for example',
    ],
    [
      { y: [{ field: 'amount', compute: 'sum' }, { field: 'margin' }] },
      '"margin" has no computation, another measure has one: give one to each, or to none',
    ],
    [
      { y: [{ field: 'amount', compute: 'median' }] },
      '"median" is unknown: this source computes sum, avg, count, min, max',
    ],
  ])('refuses %j', (change, message) => expect(() => check(change)).toThrow(message))

  it('refuses the bins that a source does not make', () => {
    const x = { field: 'size', bins: { count: 20 } }
    const query = questionOf({ ...SPEC, x, y: [{ field: 'size', compute: 'count' }] })
    expect(() => checkQuestion(query, { ...capabilities, bins: false })).toThrow(
      'this source cannot group by bins',
    )
  })
})
