/**
 * The histogram, from the data to the shapes: the classes of the numbers, and bars that go from
 * one bound to the next.
 */

import { describe, expect, it } from 'vitest'

import type { Columns, Value } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { Bins, ChartSpec } from '../src/contracts/spec'
import { questionOf, withClasses } from '../src/data/question'
import { shortOf } from '../src/dates/names'
import { PAGE } from '../src/draw/theme'
import { dataProvider, describeInEnglish, settleOptions } from '../src/index'
import { layout } from '../src/scene/layout'
import { modelOf } from '../src/scene/model'
import { tellReading } from '../src/scene/reading'
import type { Scene, Spot } from '../src/scene/shapes'
import { settleSpec } from '../src/settings/spec'

const { signal } = new AbortController()
const COUNT = [{ field: 'n', compute: 'count' }]

/**
 * Classes of some numbers, each with its count.
 */
async function classesOf(n: Value[], bins: Bins) {
  const table = await dataProvider({ n }).read(
    { groups: [{ field: 'n', bins }], measures: COUNT },
    signal,
  )
  const counts = table.columns[1]?.values ?? []
  const classes = (table.classes ?? []).map(({ from, to }, row) => [from, to, counts[row]])
  return { classes, notes: table.notes, table }
}

describe('classes', () => {
  it('hold their lower bound, and leave the upper one to the next class', async () => {
    const { classes, table } = await classesOf([0, 9.99, 10, 35], { width: 10 })
    expect(classes).toEqual([
      [0, 10, 2],
      [10, 20, 1],
      [20, 30, 0],
      [30, 40, 1],
    ])
    expect(table.absent).toEqual([2])
  })

  it('put a decimal in the class that starts at it', async () => {
    const { classes } = await classesOf([0.3, 0.7, -0.1], { width: 0.1, empty: 'omit' })
    expect(classes).toEqual([
      [-0.1, 0, 1],
      [0.3, 0.4, 1],
      [0.7, 0.8, 1],
    ])
  })

  it('leave out the rows beyond the bounds and those without a number, counted', async () => {
    const { classes, notes } = await classesOf([-1, 0, 25, 26, null], {
      width: 10,
      min: 0,
      max: 25,
    })
    expect(classes).toEqual([
      [0, 10, 1],
      [10, 20, 0],
      [20, 25, 1],
    ])
    expect(notes).toEqual([
      { code: 'without-number', count: 1 },
      { code: 'beyond-classes', count: 2 },
    ])
  })

  it.each([
    ['a round width', [0.5, 99], { count: 20 }, 5, 20],
    ['whole numbers', [1, 4], { count: 20 }, 1, 4],
    ['one number', [7, 7], { count: 20 }, 1, 1],
    ['both sides of 0', [-5, 5], { count: 1 }, 5000, 2],
    ['exactly between two bounds', [1, 2], { count: 3, min: 0, max: 100 }, 33.33, 3],
  ] as const)('are made by their number: %s', async (_, numbers, bins, width, count) => {
    const { classes } = await classesOf([...numbers], bins)
    expect(classes).toHaveLength(count)
    expect(Number(classes[0]?.[1]) - Number(classes[0]?.[0])).toBeCloseTo(width)
  })

  it('are not filled beyond what the memory holds', async () => {
    const { classes, notes } = await classesOf([0, 1e9], { width: 1 })
    expect(classes).toHaveLength(2)
    expect(notes).toEqual([{ code: 'periods-not-filled', count: 1 }])
  })

  it('refuse bounds that leave no room', async () => {
    await expect(classesOf([1], { min: 5, max: 5 })).rejects.toThrow('a number above 5')
  })
})

/**
 * Draws a histogram, texts at 6 pixels a character.
 */
async function draw(
  data: Columns,
  spec: Partial<ChartSpec> = {},
  options: ChartOptions = {},
): Promise<Scene & { title: (place: number) => string }> {
  const settings = settleOptions({ legend: { place: 'none' }, ...options })
  const own = settleSpec({ kind: 'histogram', x: { field: 'n' }, y: COUNT, ...spec })
  const settled = withClasses(own, settings)
  const table = await dataProvider(data).read(questionOf(settled), signal)
  const setting = {
    spec: settled,
    options: settings,
    size: { width: 600, height: 300 },
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: (value: number | string, _field: string, place: string) =>
      place === 'tick' ? shortOf(String(value)) : String(value),
    describe: describeInEnglish,
  }
  const scene = layout(modelOf(table, settled), setting)
  const title = (place: number) =>
    scene.plot === null ? '' : tellReading(scene.plot, { place, series: -1 }, setting).title
  return { ...scene, title }
}

const texts = ({ shapes }: Scene) =>
  shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))
const boxes = ({ spots }: Scene) => spots.map(({ box }) => box as NonNullable<Spot['box']>)

describe('histogram', () => {
  const n = [0, 5, 12, 14, 38]

  it('has classes without being asked, those of the settings', async () => {
    const scene = await draw({ n }, {}, { histogram: { classes: 4 } })
    expect(scene.plot?.positions).toHaveLength(4)
    expect(scene.title(1)).toBe('10 – 20')
    expect(texts(scene)).toEqual(expect.arrayContaining(['0', '10', '20', '30', '40']))
  })

  it('touches from one class to the next, a pixel apart', async () => {
    const [first, second] = boxes(await draw({ n }, { x: { field: 'n', bins: { width: 10 } } }))
    expect((second?.left ?? 0) - (first?.right ?? 0)).toBeCloseTo(1)
  })

  it('draws the last class as narrow as its bounds', async () => {
    const bins = { width: 10, min: 0, max: 45 }
    const own = boxes(await draw({ n: [...n, 44] }, { x: { field: 'n', bins } }))
    const width = (at: number) => (own.at(at)?.right ?? 0) - (own.at(at)?.left ?? 0) + 1
    expect(width(-1) / width(0)).toBeCloseTo(0.5)
  })

  it('writes the bounds given on the axis', async () => {
    const bins = { width: 1, min: 0, max: 39 }
    expect(texts(await draw({ n }, { x: { field: 'n', bins } }))).toContain('39')
  })

  it('names the classes side by side when the empty ones are left out', async () => {
    const x = { field: 'n', bins: { width: 10, empty: 'omit' as const } }
    const scene = await draw({ n }, { x })
    expect(texts(scene)).toEqual(expect.arrayContaining(['0 – 10', '10 – 20', '30 – 40']))
    expect(texts(scene)).not.toContain('20 – 30')
  })

  it('puts its series on one another', async () => {
    const data = { n: [1, 2, 3], s: ['a', 'b', 'a'] }
    const x = { field: 'n', bins: { width: 10 } }
    const [low, high] = boxes(await draw(data, { x, series: { field: 's' } }))
    expect(high?.left).toBeCloseTo(low?.left ?? 0)
    expect(Math.abs((high?.bottom ?? 0) - (low?.top ?? 0))).toBeLessThanOrEqual(2)
  })

  it('draws classes already computed, each from its start', async () => {
    const scene = await draw({ n: [0, 10, 30], c: [4, 2, 1] }, { y: [{ field: 'c' }] })
    expect(scene.title(0)).toBe('0 – 10')
    expect(texts(scene)).toContain('40')
  })

  it('draws slices of dates, its bars touching', async () => {
    const data = { n: ['2026-01-04', '2026-02-03', '2026-03-31'] }
    const own = boxes(await draw(data, { x: { field: 'n', step: 'month' } }, { edges: 'full' }))
    expect((own[1]?.left ?? 0) - (own[0]?.right ?? 0)).toBeCloseTo(1)
  })

  it('puts a fixed line at its value, between the edges', async () => {
    const x = { field: 'n', bins: { width: 10 } }
    const scene = await draw({ n }, { x }, { references: [{ axis: 'x', at: 20 }] })
    const line = scene.shapes.find(({ attributes }) => attributes['stroke-dasharray'] === '6 4')
    const away = Number(line?.attributes.x1) - (boxes(scene)[1]?.right ?? 0)
    // In the space between the two classes, to the pixel.
    expect(Math.abs(away - 0.5)).toBeLessThanOrEqual(0.5)
  })

  it('refuses classes elsewhere than on X', () => {
    const series = { field: 's', bins: { width: 1 } }
    expect(() => settleSpec({ kind: 'bars', x: { field: 'n' }, y: COUNT, series })).toThrow(
      'classes of numbers go with X alone',
    )
  })
})
