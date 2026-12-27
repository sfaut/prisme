/**
 * The lines, from the data to the shapes: what a reader would take for a figure must be one.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import type { ChartOptions } from '../src/contracts/options'
import type { Columns } from '../src/contracts/data'
import type { ChartSpec, Period, Interval } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { partialEnds } from '../src/dates/coverage'
import { parentOf, readName, shortOf } from '../src/dates/names'
import { PERIODS, intervalsOf } from '../src/dates/intervals'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { scaleNumbers } from '../src/scene/axes'
import { layout } from '../src/scene/layout'
import { modelOf } from '../src/scene/model'
import { reduce } from '../src/scene/reduce'
import type { Scene } from '../src/scene/shapes'
import { crop, flatten, type Position, traceWithin } from '../src/scene/trace'
import { completeSpec } from '../src/settings/spec'

const SIZE = { width: 600, height: 300 }

/**
 * Draws data, texts at 6 pixels a character.
 */
async function draw(
  data: Columns,
  spec: Omit<ChartSpec, 'kind'>,
  options: ChartOptions = {},
  size = SIZE,
): Promise<Scene> {
  const settled = completeSpec({ kind: 'line', ...spec })
  const table = await dataSource(data).read(questionOf(settled), new AbortController().signal)
  return layout(modelOf(table, settled, asIs), {
    spec: settled,
    options: completeOptions({ legend: { place: 'none' }, ...options }),
    size,
    theme: PAGE,
    measure: (text) => text.length * 6,
    format: (value, _field, place) => (place === 'tick' ? shortOf(String(value)) : String(value)),
    describe: describeInEnglish,
  })
}

const texts = ({ shapes }: Scene) =>
  shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))
const paths = ({ shapes }: Scene) =>
  shapes.filter(({ name, attributes }) => name === 'path' && attributes.fill === 'none')
const areas = ({ shapes }: Scene) => shapes.filter(({ attributes }) => 'fill-opacity' in attributes)
const heights = ({ spots }: Scene, series = 0) =>
  spots.filter((spot) => spot.series === series).map(({ y }) => y)

/**
 * Every position of a trace.
 */
const positions = (d: unknown) =>
  [...String(d).matchAll(/(-?[\d.]+),(-?[\d.]+)/g)].map(
    ([, x, y]) => [Number(x), Number(y)] as const,
  )

const days = (from: string, count: number) =>
  Array.from({ length: count }, (_, day) =>
    new Date(Date.parse(from) + day * 86_400_000).toISOString().slice(0, 10),
  )

describe('names of dates', () => {
  it.each(PERIODS)('reads back the name of a %s', (period) => {
    const intervals = intervalsOf(period)
    for (const index of [-30, -1, 0, 1, 29]) {
      const start = intervals.startOf(index)
      expect(readName(intervals.nameOf(index))).toEqual({ start, unit: period })
    }
  })

  it.each([
    ['2026-01', '2026', '01'],
    ['2026-Q1', '2026', 'Q1'],
    ['2026-W05', '2026', 'W05'],
    ['2026-01-04', '2026-01', '04'],
    ['2026-01-04T10', '2026-01-04', '10:00'],
    ['2026-01-04T10:20', '2026-01-04', '10:20'],
    ['2026', '', '2026'],
    ['202X', '', '202X'],
  ])('parts %s', (name, parent, short) => {
    expect([parentOf(name), shortOf(name)]).toEqual([parent, short])
  })

  it.each(['2026-Q5', '2026-H0', '2026-W54', 'May', '2026-13'])('refuses %s', (name) => {
    expect(readName(name)).toBeNull()
  })
})

describe('slices covered in part', () => {
  it.each<[string, Period | Interval, string, string, string, string, boolean, boolean]>([
    ['whole', 'month', '2026-01', '2026-02', '2026-01-01', '2026-02-28', false, false],
    ['both ends', 'month', '2026-01', '2026-12', '2026-01-12', '2026-12-20', true, true],
    [
      'a day is whole at any hour',
      'day',
      '2026-01-04',
      '2026-01-05',
      '2026-01-04 09:30',
      '2026-01-05 11:00',
      false,
      false,
    ],
    [
      'months as they are written',
      'quarter',
      '2026-Q1',
      '2026-Q2',
      '2026-01',
      '2026-06',
      false,
      false,
    ],
    [
      'a quarter without its last month',
      'quarter',
      '2026-Q1',
      '2026-Q2',
      '2026-01',
      '2026-05',
      false,
      true,
    ],
    [
      'hours',
      'hour',
      '2026-01-04T09',
      '2026-01-04T11',
      '2026-01-04 09:30',
      '2026-01-04 11:59',
      true,
      false,
    ],
    [
      'free slices',
      { every: 10, unit: 'day' },
      '2025-12-27',
      '2026-01-06',
      '2025-12-27',
      '2026-01-10',
      false,
      true,
    ],
  ])('%s', (_, step, a, z, from, to, first, last) => {
    const ends = partialEnds([a, z], step, { from, to })
    expect([ends.first < 1, ends.last < 1]).toEqual([first, last])
  })

  const sales = { at: ['2026-01-01', '2026-02-10', '2026-03-31', '2026-04-05'], n: [10, 20, 30, 2] }
  const spec = { x: { field: 'at', period: 'month' as const }, y: [{ field: 'n', compute: 'sum' }] }

  it('draws them dashed, the figures unchanged', async () => {
    const scene = await draw(sales, spec)
    const [solid, dashed] = paths(scene)
    expect(solid?.attributes['stroke-dasharray']).toBeUndefined()
    expect(dashed?.attributes['stroke-dasharray']).toBe('4 4')
    expect(positions(dashed?.attributes.d)[0]).toEqual(positions(solid?.attributes.d).at(-1))
    expect(scene.spots).toHaveLength(4)
    expect(texts(scene).join()).not.toContain('Incomplete')
  })

  it('draws them as the others when asked, and says so', async () => {
    const scene = await draw(sales, spec, { edges: 'full' })
    expect(paths(scene)).toHaveLength(1)
    expect(texts(scene)).toContain('Incomplete: 2026-04')
  })

  it('says it of a slice alone, which has no line to dash', async () => {
    const scene = await draw({ at: ['2026-01-12'], n: [1] }, spec)
    expect(texts(scene)).toContain('Incomplete: 2026-01')
    expect(scene.spots[0]?.x).toBeGreaterThan(200)
  })
})

describe('axis of dates', () => {
  const byDay = (from: string, count: number, width: number) =>
    draw(
      { at: days(from, count), n: days(from, count).map((_, i) => i) },
      { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
      {},
      { width, height: 300 },
    )

  it.each([
    [10, 600, '2026-01'],
    [60, 600, '2026-02'],
    [365, 600, '2026'],
    [365, 200, '2026'],
    [3650, 600, '2030'],
    [20_000, 300, '2050'],
  ])(
    'writes %i days in %i pixels, the longer period told, no text over another',
    async (count, width, told) => {
      const scene = await byDay('2026-01-01', count, width)
      expect(texts(scene)).toContain(told)
      const rows = new Map<number, [number, number][]>()
      for (const { text = '', attributes } of scene.shapes) {
        if (attributes['text-anchor'] !== 'middle') continue
        const [x, half] = [Number(attributes.x), text.length * 3]
        const row = rows.get(Number(attributes.y)) ?? []
        rows.set(Number(attributes.y), [...row, [x - half, x + half]])
      }
      expect(rows.size).toBeGreaterThan(0)
      for (const row of rows.values()) {
        row.forEach(([left, right], index) => {
          expect(left).toBeGreaterThan(row[index - 1]?.[1] ?? -0.1)
          expect(right).toBeLessThanOrEqual(width + 0.1)
        })
      }
    },
  )

  it('never loses the year of a month, and parts two years', async () => {
    const at = Array.from(
      { length: 24 },
      (_, i) => `${2025 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}`,
    )
    const scene = await draw(
      { at, n: at.map((_, i) => i) },
      { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
    )
    expect(texts(scene)).toEqual(expect.arrayContaining(['01', '2025', '2026']))
  })

  it('parts two years between December and January, whichever months are written', async () => {
    const at = Array.from(
      { length: 24 },
      (_, i) => `${2025 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}`,
    )
    for (const width of [600, 200]) {
      const scene = await draw(
        { at, n: at.map(() => 1) },
        { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
        {},
        { width, height: 300 },
      )
      const line = scene.shapes.find(
        ({ name, attributes }) => name === 'line' && attributes.x1 === attributes.x2,
      )
      const [december = 0, january = 0] = scene.spots.slice(11, 13).map(({ x }) => x)
      expect(line?.attributes.x1).toBeCloseTo((december + january) / 2)
    }
  })

  it('gives a month without data its room', async () => {
    const scene = await draw(
      { at: ['2026-01', '2026-02', '2026-06'], n: [1, 2, 3] },
      { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
    )
    const [a = 0, b = 0, c = 0] = scene.spots.map(({ x }) => x)
    expect((c - b) / (b - a)).toBeCloseTo(4)
  })

  it('puts dates in order, whatever that of the data', async () => {
    const scene = await draw(
      { at: ['2026-03', '2026-01', '2026-02'], n: [30, 10, 20] },
      { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
    )
    expect(heights(scene)).toEqual(heights(scene).toSorted((a, b) => b - a))
  })

  it('names free slices where they stand', async () => {
    const scene = await draw(
      { at: days('2026-01-01', 30), n: days('2026-01-01', 30).map(() => 1) },
      {
        x: { field: 'at', period: { every: 10, unit: 'day' } },
        y: [{ field: 'n', compute: 'sum' }],
      },
    )
    expect(texts(scene)).toEqual(expect.arrayContaining(['27', '06', '16', '26', '2026-01']))
  })

  it('says which dates are taken together', async () => {
    const scene = await draw(
      { at: ['2024-03-01', '2026-03-09'], n: [1, 2] },
      { x: { field: 'at', part: 'month' }, y: [{ field: 'n', compute: 'sum' }] },
    )
    expect(texts(scene)).toContain('Dates from 2024-03-01 to 2026-03-09, taken together')
  })

  it('leaves out a figure without a date, and tells it', async () => {
    const scene = await draw(
      { at: ['2026-01', null, '2026-02'], n: [1, 2, 3] },
      { x: { field: 'at', type: 'date' }, y: [{ field: 'n' }] },
    )
    expect(scene.spots).toHaveLength(2)
    expect(texts(scene)).toContain('Rows left out for want of a date: 1')
  })
})

describe('axes of numbers', () => {
  const spec = { x: { field: 'x' }, y: [{ field: 'n' }] }

  it('places a number where its value says', async () => {
    const scene = await draw({ x: [10, 0, 5], n: [3, 1, 2] }, spec)
    const [a = 0, b = 0, c = 0] = scene.spots.map(({ x }) => x)
    expect(b - a).toBeCloseTo(c - b)
  })

  it('cuts what lies beyond the bounds given, and counts it', async () => {
    const data = { x: ['a', 'b', 'c', 'd'], n: [0, 10, 5, 20] }
    for (const curve of ['straight', 'smooth', 'step'] as const) {
      const scene = await draw(data, spec, {
        line: { area: true, curve, points: 'all' },
        axes: { y: { min: 4, max: 12 } },
      })
      const ys = [...paths(scene), ...areas(scene)].flatMap(({ attributes }) =>
        positions(attributes.d).map(([, y]) => y),
      )
      const bottom = Math.max(...ys)
      expect(Math.min(...ys)).toBeCloseTo(8)
      expect(bottom).toBeLessThan(290)
      expect(scene.spots.map(({ place }) => place)).toEqual([1, 2])
      expect(texts(scene)).toContain('Values beyond the bounds of the axes: 2')
    }
  })

  it.each([
    [{ min: 180, max: 450 }, ['180', '250', '300', '350', '400', '450']],
    [{ min: 183.5 }, ['183.5']],
    [{ min: 3, max: 700, scale: 'log' as const }, ['3', '700']],
    [{ min: 0, max: 500 }, ['0', '100', '200', '300', '400', '500']],
  ])('writes the bounds given: %j', async (y, written) => {
    const scene = await draw({ x: ['a', 'b'], n: [190, 420] }, spec, { axes: { y } })
    expect(texts(scene)).toEqual(expect.arrayContaining(written))
    const heights = scene.shapes
      .filter(({ attributes }) => attributes['text-anchor'] === 'end')
      .map(({ attributes }) => Number(attributes.y))
      .toSorted((a, b) => a - b)
    heights.forEach((y, index) => expect(y - (heights[index - 1] ?? -99)).toBeGreaterThan(12))
  })

  it('tells the figures that a logarithmic axis cannot show', async () => {
    const scene = await draw({ x: ['a', 'b', 'c'], n: [1, 0, 1000] }, spec, {
      axes: { y: { scale: 'log' } },
    })
    expect(texts(scene)).toEqual(
      expect.arrayContaining([
        '1',
        '10',
        '100',
        '1000',
        'Points left out, 0 or below on a logarithmic axis: 1',
      ]),
    )
    expect(scene.spots).toHaveLength(2)
  })

  it('starts at 0 when asked, and always under an area', async () => {
    const data = { x: ['a', 'b'], n: [50, 60] }
    expect(texts(await draw(data, spec))).not.toContain('0')
    expect(texts(await draw(data, spec, { axes: { y: { fromZero: true } } }))).toContain('0')
    expect(texts(await draw(data, spec, { line: { area: true } }))).toContain('0')
  })

  it.each<[ChartOptions, string]>([
    [
      { axes: { y: { min: 5, max: 5 } } },
      'options.axes.y.max is 5: give a number above 5, the lowest',
    ],
    [{ axes: { y: { min: 0, scale: 'log' } } }, 'options.axes.y.min is 0: give a number above 0'],
  ])('refuses %j', async (options, message) => {
    await expect(draw({ x: ['a'], n: [1] }, spec, options)).rejects.toThrow(message)
  })

  it.each([
    [[4155, 5073], 5],
    [[0.001, 5_000_000], 5],
    [[1e-9, 1e12], 4],
    [[7, 7], 4],
  ] as [[number, number], number][])(
    'writes readable values between %j on a logarithmic axis',
    (bounds, count) => {
      const scale = scaleNumbers(
        bounds,
        { min: 'auto', max: 'auto', scale: 'log' },
        [100, 0],
        count,
        'y',
      )
      const ticks = scale.ticks(count)
      expect(ticks.length).toBeGreaterThan(1)
      expect(ticks.length).toBeLessThan(count * 2)
      for (const tick of ticks) expect(Number.isFinite(scale.at(tick))).toBe(true)
    },
  )
})

describe('stacks', () => {
  const spec = { x: { field: 'x' }, y: [{ field: 'n' }], series: { field: 's' } }
  const data = { x: ['a', 'a', 'b', 'b'], s: ['p', 'q', 'p', 'q'], n: [10, 30, 20, 20] }

  it('adds the series up, the areas filled at 25% under every line', async () => {
    const scene = await draw(data, { ...spec, stack: 'value' }, { line: { points: 'all' } })
    expect(areas(scene).map(({ attributes }) => attributes['fill-opacity'])).toEqual([0.25, 0.25])
    // 40 in all at both places: the top line is flat, at the top.
    expect(heights(scene, 1)).toEqual([8, 8])
    const order = scene.shapes
      .map(({ name, attributes }) =>
        'fill-opacity' in attributes ? 0 : name === 'path' ? 1 : name === 'circle' ? 2 : -1,
      )
      .filter((kind) => kind >= 0)
    expect(order).toEqual(order.toSorted())
  })

  it('gives the shares of a whole', async () => {
    const scene = await draw(data, { ...spec, stack: 'share' })
    expect(texts(scene)).toEqual(expect.arrayContaining(['0', '25', '50', '75', '100']))
    const [a = 0, b = 0] = heights(scene)
    const [top = 0] = heights(scene, 1)
    expect(b - top).toBeCloseTo((a - top) * (50 / 75))
  })

  it('draws the line of the whole at 100 without a break, smooth and dashed at its ends', async () => {
    const at = Array.from({ length: 12 }, (_, i) => `2026-${String(i + 1).padStart(2, '0')}-10`)
    const long = {
      x: [...at, ...at, ...at],
      s: [...at.map(() => 'p'), ...at.map(() => 'q'), ...at.map(() => 'r')],
      n: Array.from({ length: 36 }, (_, i) => 0.1 + ((i * 37) % 11) / 3),
    }
    const x = { field: 'x', period: 'month' as const }
    const y = [{ field: 'n', compute: 'sum' }]
    const scene = await draw(
      long,
      { x, y, series: { field: 's' }, stack: 'share' },
      { line: { curve: 'smooth' } },
    )
    const solid = paths(scene).filter(({ attributes }) => !('stroke-dasharray' in attributes))
    expect(solid.map(({ attributes }) => String(attributes.d).match(/M/g)?.length)).toEqual([
      1, 1, 1,
    ])
  })

  it('puts what is negative under 0', async () => {
    const scene = await draw({ ...data, n: [10, -30, 20, -20] }, { ...spec, stack: 'value' })
    expect(heights(scene, 1)[0]).toBeGreaterThan(heights(scene, 0)[0] as number)
    expect(texts(scene)).toContain('0')
  })

  it.each<[Columns, Partial<ChartSpec>, ChartOptions, string]>([
    [
      { ...data, n: [10, -30, 20, 20] },
      { stack: 'share' },
      {},
      '"a" has a negative value, which has no share',
    ],
    [data, { stack: 'value' }, { axes: { y: { scale: 'log' } } }, 'a stack starts at 0'],
  ])('refuses what would lie', async (columns, stack, options, message) => {
    await expect(draw(columns, { ...spec, ...stack }, options)).rejects.toThrow(message)
  })

  it('cuts a stack only where no series has a figure', async () => {
    const holes = {
      x: ['a', 'a', 'b', 'b', 'c', 'c', 'd', 'd'],
      s: ['p', 'q', 'p', 'q', 'p', 'q', 'p', 'q'],
      n: [1, 1, null, 1, null, null, 1, 1],
    }
    const scene = await draw(holes, { ...spec, stack: 'value' })
    expect(paths(scene)[0]?.attributes.d).toMatch(/^M[^M]*$/)
    expect(scene.spots.filter(({ series }) => series === 0).map(({ place }) => place)).toEqual([
      0, 3,
    ])
  })
})

describe('points without a value', () => {
  const data = { x: ['a', 'b', 'c', 'd', 'e'], n: [4, 4, null, 2, 2] }
  const spec = { x: { field: 'x' }, y: [{ field: 'n' }] }
  const moves = (d: unknown) => String(d).match(/M/g)?.length

  it('are cut, joined, dashed or at 0', async () => {
    const [cut] = paths(await draw(data, spec))
    expect(moves(cut?.attributes.d)).toBe(2)
    const [joined, ...none] = paths(await draw(data, spec, { line: { missing: 'join' } }))
    expect([moves(joined?.attributes.d), none.length]).toEqual([1, 0])
    const [solid, dashed] = paths(await draw(data, spec, { line: { missing: 'dashed' } }))
    expect(moves(solid?.attributes.d)).toBe(2)
    expect(positions(dashed?.attributes.d)).toHaveLength(2)
    const zero = await draw(data, spec, { line: { missing: 'zero' } })
    expect(moves(paths(zero)[0]?.attributes.d)).toBe(1)
    expect(texts(zero)).toContain('0')
  })
})

describe('texts of X', () => {
  const names = [
    'Paris Saint-Germain',
    'Lyon Part-Dieu',
    'Marseille Vieux-Port',
    'Lille Grand-Place',
    'Nantes Centre',
    'Brest Centre',
    'Nice Centre',
    'Metz Centre',
  ]
  const spec = { x: { field: 'x' }, y: [{ field: 'n' }] }
  const write = (overflow: 'auto' | 'thin' | 'rotate' | 'wrap', width = 600) =>
    draw(
      { x: names, n: names.map((_, i) => i) },
      spec,
      { axes: { x: { labels: { overflow } } } },
      { width, height: 300 },
    )

  it('are cut, thinned, turned or put on several lines', async () => {
    expect(texts(await write('auto')).filter((text) => text.endsWith('…')).length).toBeGreaterThan(
      4,
    )
    const thinned = texts(await write('thin'))
    expect(thinned).toEqual(expect.arrayContaining(['Paris Saint-Germain', 'Nice Centre']))
    expect(thinned).not.toContain('Lyon Part-Dieu')
    const turned = (await write('rotate')).shapes.filter(
      ({ attributes }) => 'transform' in attributes,
    )
    expect(turned).toHaveLength(8)
    for (const { text = '', attributes } of turned) {
      const [, x] = /translate\((\d+)/.exec(String(attributes.transform)) ?? []
      expect(Number(x) - text.length * 6 * Math.SQRT1_2).toBeGreaterThan(-1)
    }
    expect(texts(await write('wrap'))).toEqual(expect.arrayContaining(['Nantes', 'Centre']))
  })

  it('are thinned rather than cut to nothing', async () => {
    expect(texts(await write('auto', 250)).some((text) => text.endsWith('…'))).toBe(false)
  })
})

describe('traces', () => {
  const line: Position[] = [
    [0, 0],
    [10, 10],
    [20, 0],
  ]

  it('are cut where they cross a bound', () => {
    expect(crop(line, 1, 5, 20)).toEqual([
      [
        [5, 5],
        [10, 10],
        [15, 5],
      ],
    ])
    expect(crop(line, 1, 0, 5)).toEqual([
      [
        [0, 0],
        [5, 5],
      ],
      [
        [15, 5],
        [20, 0],
      ],
    ])
    expect(crop(line, 1, 4, 5)).toEqual([
      [
        [4, 4],
        [5, 5],
      ],
      [
        [15, 5],
        [16, 4],
      ],
    ])
    expect(crop(line, 1, 20, 30)).toEqual([])
    expect(crop(line, 0, 0, 20)).toEqual([line])
  })

  it('pass by their points once made straight', () => {
    for (const curve of ['straight', 'smooth', 'step'] as const) {
      const flat = flatten(line, curve)
      expect(flat[0]).toEqual([0, 0])
      expect(flat.at(-1)).toEqual([20, 0])
      expect(flat.some(([x, y]) => curve === 'step' || (x === 10 && y === 10))).toBe(true)
    }
    expect(traceWithin(line, { left: 0, right: 20, top: 0, bottom: 5 })).toBe('M0,0L5,5M15,5L20,0')
  })
})

describe('large results', () => {
  it('keeps the ends and the extremes of each column of pixels', () => {
    const x = Array.from({ length: 1000 }, (_, i) => i / 100)
    const y = x.map((_, i) => (i === 457 ? 99 : i === 712 ? -99 : i % 7))
    const kept = reduce(x, [y])
    expect(kept).toEqual(expect.arrayContaining([0, 457, 712, 999]))
    expect(kept.length).toBeLessThanOrEqual(40)
    expect(kept).toEqual(kept.toSorted((a, b) => a - b))
  })

  it('draws 200,000 points without losing a peak, and says that it reduces them', async () => {
    const count = 200_000
    const x = Array.from({ length: count }, (_, i) => i)
    const n = x.map((i) => (i === 123_457 ? 1000 : i > 50_000 && i < 60_000 ? null : i % 100))
    const start = performance.now()
    const scene = await draw({ x, n }, { x: { field: 'x' }, y: [{ field: 'n' }] })
    expect(performance.now() - start).toBeLessThan(3000)
    expect(scene.spots.length).toBeLessThan(600 * 5)
    expect(scene.spots.some(({ place, y }) => place === 123_457 && Math.abs(y - 8) < 0.1)).toBe(
      true,
    )
    expect(String(paths(scene)[0]?.attributes.d).match(/M/g)).toHaveLength(2)
    expect(texts(scene)).toContain('Reduced to what the screen can show, peaks kept: 200000 points')
  })
})
