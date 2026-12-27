import { describe, expect, it } from 'vitest'

import type { ChartTable, Value } from '../src/contracts/data'
import type { ChartSpec } from '../src/contracts/spec'
import { toElement, toText } from '../src/draw/svg'
import { PAGE } from '../src/draw/theme'
import { describeInEnglish, settleOptions } from '../src/index'
import { layout, type Setting } from '../src/scene/layout'
import { type Model, modelOf } from '../src/scene/model'

const SPEC: ChartSpec = {
  kind: 'lines',
  x: { field: 'month' },
  y: [{ field: 'amount' }],
  series: { field: 'country' },
}

/**
 * Table of months, countries and amounts.
 */
function tableOf(rows: [Value, Value, number | null][], absent: number[] = []): ChartTable {
  return {
    columns: ['month', 'country', 'amount'].map((name, index) => ({
      name,
      type: index === 2 ? 'number' : 'text',
      values: rows.map((row) => row[index] ?? null),
    })),
    absent,
  }
}

const TABLE = tableOf([
  ['01', 'France', 0],
  ['01', 'Belgique', 50],
  ['02', 'France', 100],
  ['03', 'France', 40],
  ['03', 'Belgique', 60],
])

const SETTING: Setting = {
  spec: SPEC,
  options: settleOptions({ legend: { place: 'none' } }),
  size: { width: 400, height: 200 },
  theme: PAGE,
  measure: (text) => text.length * 6,
  format: String,
  describe: describeInEnglish,
}

const place = (model: Model, size = SETTING.size, options = {}) =>
  layout(model, {
    ...SETTING,
    options: settleOptions({ legend: { place: 'none' }, ...options }),
    size,
  })

describe('model', () => {
  it('gives each series one figure per value of X', () => {
    const { x, series } = modelOf(TABLE, SPEC)
    expect(x).toEqual(['01', '02', '03'])
    expect(series.map(({ name, color, values }) => [name, color, values])).toEqual([
      ['France', 0, [0, 100, 40]],
      ['Belgique', 1, [50, null, 60]],
    ])
  })

  it('keeps the color of a series that moves', () => {
    const { series } = modelOf(TABLE, { ...SPEC, order: ['Belgique', 'Nowhere'] })
    expect(series.map(({ name, color }) => [name, color])).toEqual([
      ['Belgique', 1],
      ['France', 0],
    ])
  })

  it('puts the greatest X first when asked', () => {
    const { x, series } = modelOf(TABLE, { ...SPEC, sort: 'value' })
    expect(x).toEqual(['02', '03', '01'])
    expect(series[0]?.values).toEqual([100, 40, 0])
  })

  it('names the series after the measures when there are several', () => {
    const [month, , amount] = TABLE.columns
    const table = { columns: [month, amount, { ...amount, name: 'margin' }] } as ChartTable
    const once = {
      columns: table.columns.map((one) => ({ ...one, values: one.values.slice(1, 3) })),
    }
    const spec: ChartSpec = {
      kind: 'lines',
      x: { field: 'month' },
      y: [{ field: 'a' }, { field: 'b' }],
    }
    expect(modelOf(once, spec).series.map(({ name }) => name)).toEqual(['amount', 'margin'])
  })

  it('refuses two values for one point', () => {
    const twice = tableOf([
      ['01', 'France', 1],
      ['01', 'France', 2],
    ])
    expect(() => modelOf(twice, SPEC)).toThrow(
      '2 values for "01, France": say what to compute, with compute: "sum" for example',
    )
  })
})

describe('layout', () => {
  it('places the points on the scale, exactly', () => {
    const { spots } = place(modelOf(TABLE, SPEC))
    const france = spots.filter(({ series }) => series === 0)
    const [first, second, third] = france
    // The room left by "100" and by half of "03", between the two ends of the axis.
    expect(first).toMatchObject({ x: 26, y: 173 })
    expect(second).toMatchObject({ y: 8 })
    expect(third).toMatchObject({ x: 392, y: 173 - (173 - 8) * 0.4 })
    expect(spots.filter(({ series }) => series === 1)).toHaveLength(2)
  })

  it('cuts the line where a figure is missing, and shows a point left alone', () => {
    const { shapes } = place(modelOf(TABLE, SPEC))
    expect(shapes.filter(({ name }) => name === 'circle')).toHaveLength(2)
  })

  it('does not draw a period without data as a true 0', () => {
    const model = modelOf(
      tableOf(
        [
          ['01', 'a', 5],
          ['02', 'a', 0],
          ['03', 'a', 5],
        ],
        [1],
      ),
      SPEC,
    )
    expect(place(model).spots).toHaveLength(2)
    expect(place(model, undefined, { absent: 'zero' }).spots).toHaveLength(3)
  })

  it('leaves labels out when they do not fit, and keeps the others in the drawing', () => {
    const table = tableOf(
      Array.from({ length: 60 }, (_, day) => [`day number ${day}`, 'a', day] as const).map(
        ([x, name, value]) => [x, name, value],
      ),
    )
    const { shapes, width } = place(modelOf(table, SPEC))
    const labels = shapes.filter(({ text }) => text?.startsWith('day'))
    expect(labels.length).toBeLessThan(6)
    const edges = labels.map(({ attributes, text = '' }) => {
      const half = (text.length * 6) / 2
      return [Number(attributes.x) - half, Number(attributes.x) + half]
    })
    edges.forEach(([left = 0, right = 0], index) => {
      expect(left).toBeGreaterThanOrEqual(0)
      expect(right).toBeLessThanOrEqual(width)
      expect(left).toBeGreaterThan(edges[index - 1]?.[1] ?? -1)
    })
  })

  it.each([
    [1, 1],
    [20, 15],
    [4000, 3000],
  ])('gives finite positions at %i × %i', (width, height) => {
    const { shapes } = place(modelOf(TABLE, SPEC), { width, height })
    expect(JSON.stringify(shapes)).not.toMatch(/null|NaN|Infinity/)
  })

  it.each([[[5]], [[0]], [[-3]], [[1e-9, 2e-9]], [[-1e15, 1e15]]])('scales %j', (figures) => {
    const rows = figures.map(
      (figure, index) => [String(index), 'a', figure] as [string, string, number],
    )
    const { spots } = place(modelOf(tableOf(rows), SPEC))
    for (const { y } of spots) {
      expect(y).toBeGreaterThanOrEqual(8)
      expect(y).toBeLessThanOrEqual(178)
    }
  })

  it('says that a kind is not drawn yet', () => {
    expect(() =>
      layout(modelOf(TABLE, SPEC), { ...SETTING, spec: { ...SPEC, kind: 'histogram' } }),
    ).toThrow('the kind "histogram" is not drawn yet')
  })
})

describe('drawing', () => {
  const evil = '<img src=x onerror="alert(1)"> & \u0001'

  it('writes the same in the page and as a text, without running what it shows', () => {
    const table = tableOf([
      [evil, 'a', 1],
      ['b', 'a', 2],
    ])
    const scene = place(modelOf(table, SPEC), { width: 900, height: 200 })
    const element = toElement(scene, 'inherit', document)
    const parsed = new DOMParser().parseFromString(toText(scene, 'inherit'), 'image/svg+xml')
    const root = parsed.documentElement
    expect(root.querySelector('parsererror')).toBeNull()
    expect(element.querySelector('img')).toBeNull()
    expect(root.querySelector('img')).toBeNull()
    expect(root.childElementCount).toBe(element.childElementCount)
    expect(root.textContent).toBe(element.textContent?.replace('\u0001', ''))
  })
})
