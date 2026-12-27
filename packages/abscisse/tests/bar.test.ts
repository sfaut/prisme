/**
 * The bars, from the data to the shapes: the length of a bar is its figure, whatever the settings.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import type { Columns } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { shortOf } from '../src/dates/names'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { layout } from '../src/scene/layout'
import { modelOf } from '../src/scene/model'
import { spotNear } from '../src/scene/reading'
import type { Scene, Spot } from '../src/scene/shapes'
import { completeSpec } from '../src/settings/spec'

const SIZE = { width: 600, height: 300 }

/**
 * Draws bars, texts at 6 pixels a character.
 */
async function draw(
  data: Columns,
  spec: Omit<ChartSpec, 'kind'>,
  options: ChartOptions = {},
  size = SIZE,
): Promise<Scene> {
  const settled = completeSpec({ kind: 'bar', ...spec })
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
const paths = ({ shapes }: Scene) => shapes.filter(({ name }) => name === 'path')
const boxes = ({ spots }: Scene) => spots.map(({ box }) => box as NonNullable<Spot['box']>)
const tall = (scene: Scene) => boxes(scene).map(({ top, bottom }) => bottom - top)
const wide = (scene: Scene) => boxes(scene).map(({ left, right }) => right - left)

const X = { field: 'x' }
const Y = [{ field: 'n' }]
const HORIZONTAL = { direction: 'horizontal' } as const
const TWO = { x: ['a', 'a', 'b', 'b'], s: ['p', 'q', 'p', 'q'], n: [10, 30, 20, 20] }
const STACK = { x: X, y: Y, series: { field: 's' }, stack: 'value' } as const

describe('length of the bars', () => {
  it.each([
    ['upright', {}, tall],
    ['horizontal', HORIZONTAL, wide],
  ])('is in proportion to the figures, %s', async (_, direction, length) => {
    const [a = 0, b = 0, c = 0] = length(
      await draw({ x: ['a', 'b', 'c'], n: [50, 100, 25] }, { x: X, y: Y, ...direction }),
    )
    expect(b / a).toBeCloseTo(2)
    expect(a / c).toBeCloseTo(2)
  })

  it.each([
    ['upright', {}, tall],
    ['horizontal', HORIZONTAL, wide],
  ])(
    'starts at the bound given, without a word: the axis shows it, %s',
    async (_, direction, length) => {
      const data = { x: ['a', 'b'], n: [50, 100] }
      const spec = { x: X, y: Y, ...direction }
      const scene = await draw(data, spec, { axes: { y: { min: 40, max: 100 } } })
      const [a = 0, b = 0] = length(scene)
      expect(b / a).toBeCloseTo(6)
      expect(texts(scene)).toContain('40')
      expect(texts(scene).filter((text) => text.includes(' '))).toEqual([])
      const [c = 0, d = 0] = length(
        await draw({ x: ['a', 'b'], n: [-50, -100] }, spec, {
          axes: { y: { min: -100, max: -40 } },
        }),
      )
      expect(d / c).toBeCloseTo(6)
    },
  )

  it('is cut at the bounds given, and told', async () => {
    for (const direction of ['vertical', 'horizontal'] as const) {
      const scene = await draw(
        { x: ['a', 'b'], n: [50, 100] },
        { x: X, y: Y, direction },
        { axes: { y: { max: 50 } } },
      )
      const [a = 0, b = 0] = direction === 'vertical' ? tall(scene) : wide(scene)
      expect(b).toBeCloseTo(a)
      expect(texts(scene)).toContain('Values beyond the bounds of the axes: 1')
    }
  })

  it('goes the other way below 0', async () => {
    const data = { x: ['a', 'b'], n: [10, -10] }
    const [up, down] = boxes(await draw(data, { x: X, y: Y }))
    expect(down?.top).toBeCloseTo(up?.bottom as number)
    const [right, left] = boxes(await draw(data, { x: X, y: Y, ...HORIZONTAL }))
    expect(left?.right).toBeCloseTo(right?.left as number)
  })

  describe.each([
    ['upright', {}],
    ['horizontal', HORIZONTAL],
  ])('on a logarithmic axis, %s', (_, way) => {
    const log = { axes: { y: { scale: 'log' as const } } }
    const lengths = async (n: number[], options: ChartOptions = log) => {
      const scene = await draw({ x: n.map((_, i) => `c${i}`), n }, { x: X, y: Y, ...way }, options)
      const horizontal = 'direction' in way
      return boxes(scene).map(({ left, right, top, bottom }) =>
        horizontal ? right - left : bottom - top,
      )
    }

    it('grow by as much at each power of ten, the smallest one seen', async () => {
      const [ten = 0, hundred = 0, thousand = 0] = await lengths([10, 100, 1000])
      expect(ten).toBeGreaterThan(10)
      expect(hundred / ten).toBeCloseTo(2)
      expect(thousand / ten).toBeCloseTo(3)
    })

    it('start at the bound given', async () => {
      const options = { axes: { y: { scale: 'log' as const, min: 0.1 } } }
      const [ten = 0, hundred = 0] = await lengths([10, 100], options)
      expect(hundred / ten).toBeCloseTo(1.5)
    })

    it('leave out 0 and below, and tell it', async () => {
      const scene = await draw({ x: ['a', 'b', 'c'], n: [0, 50, -3] }, { x: X, y: Y, ...way }, log)
      expect(boxes(scene)).toHaveLength(1)
      expect(scene.shapes.flatMap(({ text }) => text ?? [])).toContain(
        describeInEnglish({ code: 'log-left-out', values: { count: 2 } }),
      )
    })
  })

  it('has no stack on a logarithmic axis', async () => {
    const spec = { x: X, y: Y, stack: 'value' as const }
    const drawn = draw({ x: ['a'], n: [1] }, spec, { axes: { y: { scale: 'log' } } })
    await expect(drawn).rejects.toThrow('a stack starts at 0')
  })
})

describe('width of the bars', () => {
  it('has a limit, and is that of the setting', async () => {
    const data = { x: ['a', 'b'], n: [1, 2] }
    expect(wide(await draw(data, { x: X, y: Y }))).toEqual([40, 40])
    expect(wide(await draw(data, { x: X, y: Y }, { bar: { maxWidth: 12 } }))).toEqual([12, 12])
    expect(
      tall(await draw(data, { x: X, y: Y, ...HORIZONTAL }, { bar: { maxWidth: 12 } })),
    ).toEqual([12, 12])
  })

  it('keeps the series of a group apart, in their order', async () => {
    for (const direction of ['vertical', 'horizontal'] as const) {
      const scene = await draw(TWO, { x: X, y: Y, series: { field: 's' }, direction })
      const sides = scene.spots
        .toSorted((a, b) => a.place - b.place || a.series - b.series)
        .map(({ box }) =>
          direction === 'vertical' ? [box?.left, box?.right] : [box?.top, box?.bottom],
        )
      sides.forEach(([from = 0], index) =>
        expect(from).toBeGreaterThanOrEqual((sides[index - 1]?.[1] ?? 0) + 2),
      )
    }
  })

  it('follows the time that the data cover', async () => {
    const sales = {
      x: ['2026-01-16', '2026-02-10', '2026-03-31', '2026-04-05'],
      n: [10, 20, 30, 2],
    }
    const spec = {
      x: { field: 'x', period: 'month' as const },
      y: [{ field: 'n', compute: 'sum' }],
    }
    const scene = await draw(sales, spec)
    const [first = 0, second = 0, , last = 0] = wide(scene)
    expect(first / second).toBeCloseTo(16 / 31)
    expect(last / second).toBeCloseTo(5 / 30)
    // January is covered at its end, April at its start.
    const gaps = boxes(scene).map(({ left }, index, all) => left - (all[index - 1]?.right ?? 0))
    // To the pixel.
    expect(Math.abs((gaps[1] ?? 0) - (gaps[2] ?? 0))).toBeLessThanOrEqual(1)
    expect(Math.abs((gaps[3] ?? 0) - (gaps[2] ?? 0))).toBeLessThanOrEqual(1)
    const full = await draw(sales, spec, { edges: 'full' })
    expect(new Set(wide(full).map(Math.round)).size).toBe(1)
    expect(texts(full)).toContain('Incomplete: 2026-01, 2026-04')
    const ratio = (scene: Scene) => (tall(scene)[0] as number) / (tall(scene)[2] as number)
    expect(ratio(full)).toBeCloseTo(ratio(scene))
  })

  it('keeps a slice hardly started visible, its bars together', async () => {
    const x = ['2026-01-01', '2026-06-30', '2026-07-01']
    const data = {
      x: [...x, ...x, ...x],
      s: ['p', 'p', 'p', 'q', 'q', 'q', 'r', 'r', 'r'],
      n: x.concat(x, x).map(() => 1),
    }
    const spec = {
      x: { field: 'x', period: 'quarter' as const },
      y: [{ field: 'n', compute: 'sum' }],
    }
    const scene = await draw(data, { ...spec, series: { field: 's' } })
    const last = scene.spots
      .filter(({ place }) => place === 2)
      .map(({ box }) => box as NonNullable<Spot['box']>)
    expect(last.map(({ left, right }) => Math.round((right - left) * 100) / 100)).toEqual([3, 3, 3])
    expect((last[1]?.left ?? 0) - (last[0]?.right ?? 0)).toBeLessThan(1)
  })

  it('leaves the room of a date without data', async () => {
    const scene = await draw(
      { x: ['2026-01', '2026-02', '2026-05'], n: [1, 2, 3] },
      { x: { field: 'x', type: 'date' }, y: Y },
    )
    const [a = 0, b = 0, c = 0] = scene.spots.map(({ x }) => x)
    expect((c - b) / (b - a)).toBeCloseTo(3, 1)
  })
})

describe('stacked bars', () => {
  it.each([
    ['upright', {}],
    ['horizontal', HORIZONTAL],
  ])('stand one over another, %s', async (_, direction) => {
    const scene = await draw(TWO, { ...STACK, ...direction })
    const ends = scene.spots
      .filter(({ series }) => series === 1)
      .map(({ x, y }) => ('direction' in direction ? x : y))
    expect(ends[0]).toBeCloseTo(ends[1] as number)
    expect(paths(scene)).toHaveLength(2)
  })

  it('goes down from 0 for what is negative', async () => {
    const scene = await draw(
      { x: ['a'], in: [30], out: [-20], fees: [-10] },
      { x: X, y: [{ field: 'in' }, { field: 'out' }, { field: 'fees' }], stack: 'value' },
    )
    const [up, out, fees] = boxes(scene)
    expect(out?.top).toBeCloseTo(up?.bottom as number)
    expect(fees?.top).toBeGreaterThanOrEqual(out?.bottom as number)
    const [down, high] = [(fees?.bottom ?? 0) - (out?.top ?? 0), (up?.bottom ?? 0) - (up?.top ?? 0)]
    expect(Math.abs(down - high)).toBeLessThanOrEqual(1)
  })

  it('keeps a small figure visible under the line that parts it', async () => {
    const scene = await draw({ x: ['a', 'a'], s: ['p', 'q'], n: [1, 99] }, STACK)
    expect(tall(scene)[0]).toBeGreaterThan(1)
  })

  it('are parted by the same line everywhere, on whole pixels', async () => {
    const n = [7, 90, 33, 41, 88, 12, 57, 63, 21, 76]
    const x = n.map((_, index) => `c${Math.floor(index / 2)}`)
    const s = n.map((_, index) => (index % 2 === 0 ? 'p' : 'q'))
    for (const direction of ['vertical', 'horizontal'] as const) {
      const { spots } = await draw({ x, s, n }, { ...STACK, direction })
      const edges = spots
        .toSorted((a, b) => a.place - b.place || a.series - b.series)
        .map(({ box = { left: 0, right: 0, top: 0, bottom: 0 } }) =>
          direction === 'vertical' ? [-box.bottom, -box.top] : [box.left, box.right],
        )
      const gaps = edges.flatMap(([from = 0], index) =>
        index % 2 === 0 ? [] : [from - (edges[index - 1]?.[1] ?? 0)],
      )
      expect(gaps).toEqual([1, 1, 1, 1, 1])
      expect(edges.every(([from = 0]) => Number.isInteger(from))).toBe(true)
    }
  })

  it('fills 100%', async () => {
    const scene = await draw(TWO, { ...STACK, stack: 'share', ...HORIZONTAL })
    expect(texts(scene)).toEqual(expect.arrayContaining(['0', '25', '50', '75', '100']))
  })
})

describe('bars of numbers and names', () => {
  it('put numbers side by side, in their order', async () => {
    const scene = await draw({ x: [1000, 1, 2], n: [3, 1, 2] }, { x: X, y: Y })
    const [a = 0, b = 0, c = 0] = scene.spots.map(({ x }) => x)
    expect(c - b).toBeCloseTo(b - a)
    expect(
      texts(scene)
        .filter((text) => ['1', '2', '1000'].includes(text))
        .slice(-3),
    ).toEqual(['1', '2', '1000'])
  })

  it('leave out the numbers beyond the bounds of X, and tell it', async () => {
    const scene = await draw(
      { x: [1, 2, 3], n: [1, 2, 3] },
      { x: X, y: Y },
      { axes: { x: { min: 2 } } },
    )
    expect(scene.spots).toHaveLength(2)
    expect(texts(scene)).toContain('Values beyond the bounds of the axes: 1')
  })

  it('put the greatest at the top', async () => {
    const scene = await draw(
      { x: ['a', 'b', 'c'], n: [1, 3, 2] },
      { x: X, y: Y, sort: 'value', ...HORIZONTAL },
    )
    const names = scene.shapes.filter(
      ({ text = '', attributes }) => 'abc'.includes(text) && attributes['text-anchor'] === 'end',
    )
    const sorted = names.toSorted((a, b) => Number(a.attributes.y) - Number(b.attributes.y))
    expect(sorted.map(({ text }) => text)).toEqual(['b', 'c', 'a'])
  })

  it('write the names whole when they lie, never one over another', async () => {
    const x = Array.from({ length: 40 }, (_, i) => `Shop of the street ${i}`)
    const scene = await draw({ x, n: x.map((_, i) => i) }, { x: X, y: Y, ...HORIZONTAL })
    const rows = scene.shapes
      .filter(({ text }) => text?.startsWith('Shop'))
      .map(({ attributes }) => Number(attributes.y))
    expect(texts(scene)).toContain('Shop of the street 0')
    rows.forEach((y, index) => expect(y).toBeGreaterThanOrEqual((rows[index - 1] ?? -99) + 12))
  })

  it('tell too many categories, never too many dates', async () => {
    const x = Array.from({ length: 51 }, (_, i) => `n${i}`)
    const note = 'Hard to read: 51 categories'
    const data = { x, n: x.map(() => 1) }
    expect(texts(await draw(data, { x: X, y: Y }))).toContain(note)
    expect(texts(await draw(data, { x: X, y: Y }, { crowdedAbove: 'none' }))).not.toContain(note)
    const dates = x.map((_, i) => new Date(Date.UTC(2026, 0, 1 + i)).toISOString().slice(0, 10))
    const scene = await draw({ ...data, x: dates }, { x: { field: 'x', type: 'date' }, y: Y })
    expect(texts(scene).join()).not.toContain('Hard')
  })
})

describe('bars thinner than a pixel', () => {
  const x = Array.from({ length: 5000 }, (_, i) =>
    new Date(Date.UTC(2010, 0, 1 + i)).toISOString().slice(0, 10),
  )
  const n = x.map((_, i) => (i === 1234 ? 900 : i === 4001 ? -300 : i % 50))

  it('keep the highest and the lowest of each pixel, and tell it', async () => {
    const scene = await draw({ x, n }, { x: { field: 'x', type: 'date' }, y: Y })
    expect(scene.spots.map(({ place }) => place)).toEqual(expect.arrayContaining([1234, 4001]))
    expect(scene.spots.length).toBeLessThanOrEqual(1200)
    expect(texts(scene)).toContain('Reduced to what the screen can show, peaks kept: 5000 points')
  })

  it('draw the longest first, for the others to show', async () => {
    const s = [...x.map(() => 'p'), ...x.map(() => 'q')]
    const scene = await draw(
      { x: [...x, ...x], s, n: [...x.map(() => 5), ...x.map(() => 10)] },
      { x: { field: 'x', type: 'date' }, y: Y, series: { field: 's' } },
    )
    const [under, over] = paths(scene)
    expect(under?.attributes.fill).not.toBe(over?.attributes.fill)
    expect(tall(scene)[0]).toBeGreaterThan(tall(scene)[1] as number)
  })
})

describe('any size', () => {
  it.each([
    [1, 1],
    [60, 40],
    [200, 80],
    [600, 2000],
  ])('gives finite positions at %i by %i', async (width, height) => {
    for (const direction of ['vertical', 'horizontal'] as const) {
      for (const stack of ['value', 'share'] as const) {
        const scene = await draw(TWO, { ...STACK, stack, direction }, {}, { width, height })
        const { shapes, spots } = scene
        expect(JSON.stringify({ shapes, spots })).not.toMatch(/NaN|null|Infinity/)
      }
    }
  })
})

describe('click', () => {
  it('finds a bar anywhere on it, and nothing far from it', async () => {
    const scene = await draw({ x: ['a', 'b'], n: [100, 100] }, { x: X, y: Y })
    const [, second] = boxes(scene)
    const { left = 0, bottom = 0, top = 0 } = second ?? {}
    const at = (x: number, y: number) => spotNear(scene.spots, x, y)
    expect(at(left + 1, bottom - 1)?.place).toBe(1)
    expect(at(left + 20, (top + bottom) / 2)?.place).toBe(1)
    expect(at(left - 60, bottom - 1)).toBeNull()
  })
})
