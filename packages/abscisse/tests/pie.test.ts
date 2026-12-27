/**
 * The pie, from the data to the shapes: the angle of a slice is its share, whatever is gathered,
 * hidden or zoomed on, and its labels never cover one another.
 */

import { describe, expect, it } from 'vitest'

import type { Columns } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { textColorOn } from '../src/scene/ink'
import { layout, type Setting } from '../src/scene/layout'
import { spread } from '../src/scene/pie/outside'
import { choose, type PieDrawing } from '../src/scene/pie/surface'
import { type Key, OTHERS, treeOf } from '../src/scene/pie/tree'
import type { Scene } from '../src/scene/shapes'
import { type Surface, surfaceOf } from '../src/scene/surface'
import { GRAYS } from '../src/settings/colors'
import { completeSpec } from '../src/settings/spec'

const PIE: ChartSpec = { kind: 'pie', x: { field: 'x' }, y: [{ field: 'n' }] }
const LEVELS: ChartSpec = { ...PIE, levels: [{ field: 'y' }, { field: 'z' }] }

/**
 * Draws a pie, texts at 6 pixels a character.
 */
async function draw(
  data: Columns,
  {
    spec = PIE,
    options = {},
    size = { width: 600, height: 300 },
    zoom = [],
  }: {
    spec?: ChartSpec
    options?: ChartOptions
    size?: { width: number; height: number }
    zoom?: Key[]
  } = {},
): Promise<{ scene: Scene; pie: PieDrawing; surface: Surface }> {
  const settled = completeSpec(spec)
  const table = await dataSource(data).read(questionOf(settled), new AbortController().signal)
  const setting: Setting = {
    spec: settled,
    options: completeOptions(options),
    size,
    theme: PAGE,
    measure: (text) => text.length * 6,
    format: (value, _field, place) =>
      place === 'share' ? `${Math.round(Number(value) * 10) / 10}%` : String(value),
    describe: describeInEnglish,
    zoom,
  }
  const scene = layout(treeOf(table, settled), setting)
  return { scene, pie: scene.pie as PieDrawing, surface: surfaceOf(scene, setting) as Surface }
}

const texts = ({ shapes }: Scene) =>
  shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))

/**
 * Slices as names and shares of the circle, in %, ring after ring.
 */
const shares = ({ slices }: PieDrawing) =>
  slices.map(({ node, start, end }) => {
    const share = Math.round((1000 * (end - start)) / (2 * Math.PI)) / 10
    return `${node.key === OTHERS ? 'Others' : String(node.key)} ${share}`
  })

const FOUR = { x: ['a', 'b', 'c', 'd'], n: [10, 40, 20, 30] }

/**
 * Two countries, two shelves each, two products a shelf.
 */
const NESTED = {
  x: ['F', 'F', 'F', 'F', 'B', 'B', 'B', 'B'],
  y: ['l', 'l', 'j', 'j', 'l', 'l', 'j', 'j'],
  z: ['p', 'q', 'r', 's', 'p', 'q', 'r', 's'],
  n: [20, 10, 20, 10, 10, 10, 10, 10],
}

/**
 * One large slice, and many small ones.
 */
const long = (count: number, size = 1) => ({
  x: ['large', ...Array.from({ length: count }, (_, index) => `s${index}`)],
  n: [100, ...Array.from({ length: count }, () => size)],
})

describe('slices', () => {
  it.each([
    ['texts, the greatest first', undefined, ['b 40', 'd 30', 'c 20', 'a 10']],
    ['the order of the data', 'data', ['a 10', 'b 40', 'c 20', 'd 30']],
  ] as const)('%s', async (_, sort, expected) => {
    const { pie } = await draw(FOUR, { spec: { ...PIE, ...(sort ? { sort } : {}) } })
    expect(shares(pie)).toEqual(expected)
  })

  it('keeps numbers in their order, and follows the order asked', async () => {
    const numbers = await draw({ x: [1, 2, 3], n: [10, 80, 10] })
    expect(shares(numbers.pie)).toEqual(['1 10', '2 80', '3 10'])
    const asked = await draw(FOUR, { spec: { ...PIE, seriesOrder: ['c', 'a'] } })
    expect(shares(asked.pie)).toEqual(['c 20', 'a 10', 'b 40', 'd 30'])
  })

  it('goes around the whole circle, without a gap', async () => {
    const { pie } = await draw({ x: ['a', 'b', 'c'], n: [0.1, 0.2, 0.7] })
    expect(pie.slices.map(({ end }) => end).at(-1)).toBeCloseTo(2 * Math.PI, 10)
    expect(pie.slices.slice(1).map(({ start }) => start)).toEqual(
      pie.slices.slice(0, -1).map(({ end }) => end),
    )
    expect(pie.model.root.value).toBe(1)
  })

  it('has no slice for a zero nor for a missing value, and a name for a missing one', async () => {
    const { pie, scene } = await draw({ x: ['a', 'b', 'c', null], n: [3, 0, null, 1] })
    expect(shares(pie)).toEqual(['a 75', 'null 25'])
    expect(texts(scene)).toContain('— 25%')
  })

  it('puts each slice under its parent, ring after ring', async () => {
    const { pie } = await draw(NESTED, { spec: LEVELS })
    expect(shares(pie)).toEqual([
      ...['F 60', 'B 40'],
      ...['l 30', 'j 30', 'l 20', 'j 20'],
      ...['p 20', 'q 10', 'r 20', 's 10', 'p 10', 'q 10', 'r 10', 's 10'],
    ])
    const out = pie.slices.filter(({ parent, start, end }) => {
      const over = pie.slices[parent]
      return over !== undefined && (start < over.start - 1e-9 || end > over.end + 1e-9)
    })
    expect(out).toEqual([])
    const [first, , second] = pie.sectors
    expect(second?.inner).toBe(first?.outer)
  })

  it('shows as many rings as asked', async () => {
    const { pie } = await draw(NESTED, { spec: LEVELS, options: { pie: { maxLevels: 1 } } })
    expect(shares(pie)).toEqual(['F 60', 'B 40'])
    expect(pie.slices.every(({ opens }) => opens)).toBe(true)
  })

  it('gives a level the shades of its parent', async () => {
    const { pie } = await draw(NESTED, { spec: LEVELS })
    const [france, belgium, books, games] = pie.slices
    expect(france?.color).not.toBe(belgium?.color)
    expect([books?.color, games?.color]).toEqual([france?.color, france?.color])
    expect([france?.opacity, books?.opacity]).toEqual([1, 0.88])
    expect(games?.opacity).toBeLessThan(0.7)
  })
})

describe('refusals', () => {
  it.each([
    [{ x: ['a', 'b'], n: [1, -2] }, PIE, '"b" has a negative value, which no slice can show'],
    [{ x: ['a', 'a'], n: [1, 2] }, PIE, '2 values for "a": say what to compute'],
    [FOUR, { ...PIE, y: [{ field: 'n' }, { field: 'n' }] }, 'a pie draws one figure, 2 given'],
    [FOUR, { ...PIE, series: { field: 'x' } }, 'a pie has no series'],
  ])('%#', async (data, spec, message) => {
    await expect(draw(data, { spec })).rejects.toThrow(message)
  })
})

describe('slices gathered', () => {
  it('gathers those under a share, at the end and in gray', async () => {
    const { pie, scene } = await draw(long(3))
    expect(shares(pie)).toEqual(['large 97.1', 'Others 2.9'])
    expect(pie.slices[1]?.color).toBe(GRAYS[1])
    expect(texts(scene)).toContain('Others (3) 2.9%')
  })

  it('gathers those beyond a number', async () => {
    const options = { pie: { others: { minShare: 0, maxSlices: 2 } } }
    const { pie } = await draw(FOUR, { options })
    expect(shares(pie)).toEqual(['b 40', 'd 30', 'Others 30'])
  })

  it.each([
    ['alone under the share', long(1), {}, ['large 99', 's0 1']],
    ['alone beyond the number', FOUR, { maxSlices: 3 }, ['b 40', 'd 30', 'c 20', 'a 10']],
    ['both thresholds off', long(3), { minShare: 0, maxSlices: 'all' as const }, 4],
    [
      'all under the share: the number alone counts',
      { x: long(99).x, n: long(99).x.map(() => 1) },
      {},
      9,
    ],
    ['never more names than colors', long(99, 90), { minShare: 0, maxSlices: 'all' as const }, 25],
  ])('%s', async (_, data, others, expected) => {
    const { pie } = await draw(data, { options: { pie: { others } } })
    expect(typeof expected === 'number' ? pie.slices.length : shares(pie)).toEqual(expected)
  })

  it('gives two slices drawn two colors, whatever lies between them in the data', async () => {
    const data = { x: Array.from({ length: 60 }, (_, index) => `s${index}`), n: [] as number[] }
    data.n = data.x.map((_, index) => (index % 24 === 3 ? 100 : 1))
    const { pie } = await draw(data)
    const named = pie.slices.filter(({ node }) => node.key !== OTHERS)
    expect(named.length).toBeGreaterThan(2)
    expect(new Set(named.map(({ color }) => color)).size).toBe(named.length)
  })

  it('opens on what it gathers, each with a color of its own', async () => {
    const { pie, scene } = await draw(long(3), {
      zoom: [OTHERS],
      options: { pie: { hole: 0.5 } },
    })
    expect(shares(pie)).toEqual(['s0 33.3', 's1 33.3', 's2 33.3'])
    expect(new Set(pie.slices.map(({ color }) => color)).size).toBe(3)
    expect(texts(scene)).toContain('‹ Others (3)')
  })
})

describe('zoom', () => {
  it('shows a slice whole, in its colors, and how to go back', async () => {
    const { pie, scene } = await draw(NESTED, { spec: LEVELS, zoom: ['F'] })
    expect(shares(pie).slice(0, 2)).toEqual(['l 50', 'j 50'])
    const whole = await draw(NESTED, { spec: LEVELS })
    expect(pie.slices[0]?.color).toBe(whole.pie.slices[0]?.color)
    expect(pie.hole).toBeGreaterThan(30)
    expect(texts(scene)).toEqual(expect.arrayContaining(['‹ F', '60']))
  })

  it('goes in with a slice, back with the center', async () => {
    const { pie } = await draw(NESTED, { spec: LEVELS, zoom: ['F'] })
    expect(choose(pie, 0)).toEqual({ values: ['F', 'l'], zoom: ['F', 'l'] })
    expect(choose(pie, -1)).toEqual({ values: null, zoom: [] })
    expect(choose(pie, pie.slices.length - 1)).toEqual({ values: ['F', 'j', 's'], zoom: null })
  })

  it('tells a slice gathered by its values in the data', async () => {
    const whole = await draw(long(3))
    expect(choose(whole.pie, 1)).toEqual({ values: null, zoom: [OTHERS] })
    const { pie } = await draw(long(3), { zoom: [OTHERS] })
    expect(choose(pie, 0)).toEqual({ values: ['s0'], zoom: null })
  })

  it('stops at the last slice that is still there', async () => {
    const { pie } = await draw(NESTED, { spec: LEVELS, zoom: ['F', 'gone', 'p'] })
    expect(pie.focus.path.map(({ key }) => key)).toEqual(['F'])
    const other = await draw(NESTED, { spec: LEVELS, zoom: ['gone'] })
    expect(other.pie.focus.path).toEqual([])
  })
})

describe('labels', () => {
  const crowd = { x: Array.from({ length: 24 }, (_, index) => `Town ${index}`), n: [] as number[] }
  crowd.n = crowd.x.map((_, index) => 1000 / (index + 1) ** 2)
  const all = { pie: { others: { minShare: 0, maxSlices: 'all' as const } } }

  it.each([
    [600, 300],
    [300, 300],
    [900, 140],
    [220, 500],
  ])('stay in the drawing, apart, beside the pie: %i × %i', async (width, height) => {
    const { pie, scene } = await draw(crowd, { options: all, size: { width, height } })
    const boxes = pie.labels.flatMap((box) => (box === undefined ? [] : [box]))
    const [{ x, outer } = { x: 0, outer: 0 }] = pie.sectors
    const wrong = boxes.filter(
      (box, index) =>
        box.left < -0.01 ||
        box.right > width + 0.01 ||
        box.top < -0.01 ||
        box.bottom > height + 0.01 ||
        (box.right > x - outer && box.left < x + outer) ||
        boxes.some(
          (other, rank) =>
            rank > index &&
            box.left < other.right &&
            other.left < box.right &&
            box.top < other.bottom - 0.01 &&
            other.top < box.bottom - 0.01,
        ),
    )
    expect(boxes.length).toBeGreaterThan(3)
    expect(wrong).toEqual([])
    expect(texts(scene).join()).not.toContain('NaN')
  })

  it('leaves out those of the smallest slices first', async () => {
    const { pie } = await draw(crowd, { options: all, size: { width: 600, height: 100 } })
    const left = pie.slices.filter((_, index) => pie.labels[index] === undefined)
    expect(left.length).toBeGreaterThan(5)
    // The slices of the left side are the smallest ones: the right side has room for its own.
    const kept = pie.slices.filter(
      ({ start }, index) => start > Math.PI && pie.labels[index] !== undefined,
    )
    const least = Math.min(...kept.map(({ node }) => node.value))
    expect(left.every(({ node }) => node.value <= least)).toBe(true)
  })

  it('shrinks the pie, down to half, then cuts the texts', async () => {
    const data = { x: ['A name of thirty letters or so', 'b'], n: [1, 1] }
    const wide = await draw(data, { size: { width: 900, height: 300 } })
    const narrow = await draw(data, { size: { width: 300, height: 300 } })
    expect(wide.pie.sectors[0]?.outer).toBe(138)
    expect(texts(wide.scene)).toContain('A name of thirty letters or so 50%')
    expect(narrow.pie.sectors[0]?.outer).toBe(69)
    expect(texts(narrow.scene)[0]).toMatch(/^A name.*…$/)
  })

  it('gives the names to the legend when nothing else tells them', async () => {
    const count = async (pie: ChartOptions['pie'], size = { width: 600, height: 300 }) => {
      const { scene } = await draw(FOUR, { options: { pie: pie ?? {} }, size })
      return scene.shapes.filter(({ name }) => name === 'rect').length
    }
    expect(await count({})).toBe(0)
    expect(await count({ labelContent: ['share'] })).toBe(4)
    expect(await count({ labels: 'none' })).toBe(4)
    expect(await count({}, { width: 90, height: 300 })).toBe(4)
  })

  it('writes inside what a slice can hold', async () => {
    const options: ChartOptions = { pie: { labels: 'inside', labelContent: ['name', 'value'] } }
    const data = { x: ['large', 'medium', 'small slice'], n: [70, 27, 3] }
    const { scene } = await draw(data, { options })
    const inside = scene.shapes.filter(({ attributes }) => attributes['pointer-events'] === 'none')
    expect(inside.map(({ text }) => text)).toEqual(['large 70', 'medium 27'])
  })

  it.each([
    [
      [50, 50, 50],
      [34, 50, 66],
    ],
    [
      [10, 100],
      [10, 100],
    ],
    [
      [0, 0, 200],
      [0, 16, 200],
    ],
    [
      [199, 200],
      [184, 200],
    ],
  ])('moves %j apart as little as it can', (wanted, expected) => {
    expect(spread(wanted, 0, 200)).toEqual(expected)
  })
})

describe('center', () => {
  it.each([
    ['none', []],
    ['total', ['100']],
    ['title', ['n']],
    ['both', ['n', '100']],
  ] as const)('%s', async (center, expected) => {
    const options: ChartOptions = { pie: { hole: 0.6, center, labels: 'none' } }
    const { scene } = await draw(FOUR, { options: { ...options, legend: { place: 'none' } } })
    expect(texts(scene)).toEqual(expected)
  })

  it('fits a long total in the hole', async () => {
    const { scene, pie } = await draw(
      { x: ['a', 'b'], n: [123_456_789_012, 1] },
      { options: { pie: { hole: 0.3 } } },
    )
    const total = scene.shapes.find(({ text }) => text === '123456789013')
    const size = Number(total?.attributes['font-size'])
    expect((12 * 6 * size) / 12).toBeLessThanOrEqual(2 * pie.hole)
  })
})

describe('notes', () => {
  const day = (date: string) => `2026-0${date}`
  const DATES = { x: ['1-05', '1-31', '2-12'].map(day), n: [1, 2, 3] }
  const sum = [{ field: 'n', compute: 'sum' }]

  it.each([
    [
      'the slices cut short',
      { x: { field: 'x', period: 'month' }, y: sum },
      'Incomplete: 2026-01, 2026-02',
    ],
    ['the dates added up', { x: { field: 'x', part: 'month' }, y: sum }, 'Dates from 2026-01-05'],
    ['averages added up', { y: [{ field: 'n', compute: 'avg' }] }, 'Slices added up from "avg"'],
  ] as [string, Partial<ChartSpec>, string][])('tells %s', async (_, spec, expected) => {
    const { scene } = await draw(DATES, { spec: { ...PIE, ...spec } })
    expect(texts(scene).join(' ')).toContain(expected)
  })

  it('warns beyond three levels, and past the number of slices set', async () => {
    const levels = ['y', 'z', 'n'].map((field) => ({ field }))
    const four = await draw(NESTED, { spec: { ...PIE, levels } })
    expect(texts(four.scene)).toContain('Hard to read: 4 levels')
    const three = await draw(NESTED, { spec: LEVELS, options: { crowdedAbove: 7 } })
    expect(texts(three.scene)).toContain('Hard to read: 8 categories')
    const usual = await draw(NESTED, { spec: LEVELS })
    expect(texts(usual.scene).join()).not.toContain('Hard')
  })

  it('says the pie in a sentence', async () => {
    const { scene } = await draw(FOUR)
    expect(scene.label).toBe('Pie of n: b 40%, d 30%, c 20%, a 10%')
  })
})

describe('reading', () => {
  it('finds each slice at its middle, under its label, and nothing around', async () => {
    const { pie, surface } = await draw(NESTED, { spec: LEVELS })
    const found = [...pie.slices.keys()].map((place) => {
      const { x, y } = surface.beside({ place, series: -1 })
      return surface.find(x, y)?.place
    })
    expect(found).toEqual([...pie.slices.keys()])
    const box = pie.labels.at(-1)
    expect(surface.find((box?.left ?? 0) + 2, (box?.top ?? 0) + 2)?.place).toBe(13)
    expect(surface.find(2, 290)).toBeNull()
  })

  it('leaves the hole alone, unless it goes back', async () => {
    const options = { pie: { hole: 0.6 } }
    const { surface } = await draw(FOUR, { options })
    expect(surface.find(300, 150)).toBeNull()
    const zoomed = await draw(NESTED, { spec: LEVELS, zoom: ['F'] })
    const [{ x, y } = { x: 0, y: 0 }] = zoomed.pie.sectors
    expect(zoomed.surface.pick(x, y)?.place).toBe(-1)
  })

  it('moves around a ring, outward and inward', async () => {
    const { surface } = await draw(NESTED, { spec: LEVELS })
    const walk = (...keys: string[]) =>
      keys.reduce<number | null>((place, key) => {
        const next = surface.move(key, place === null ? null : { place, series: -1 })
        return next?.place ?? place
      }, null)
    expect(walk('ArrowRight')).toBe(0)
    expect(walk('ArrowRight', 'ArrowRight', 'ArrowRight')).toBe(0)
    expect(walk('ArrowRight', 'ArrowLeft', 'ArrowDown')).toBe(4)
    expect(walk('ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowDown')).toBe(6)
    expect(walk('ArrowRight', 'ArrowDown', 'End', 'ArrowUp', 'ArrowUp')).toBe(1)
    expect(surface.move('a', null)).toBeNull()
  })

  it('tells the figure of a slice, and its shares', async () => {
    const { surface } = await draw(NESTED, {
      spec: LEVELS,
      zoom: ['F'],
      options: { tooltip: { total: true } },
    })
    const { title, rows, total } = surface.content({ place: 2, series: -1 })
    expect(title).toBe('F › l › p')
    expect(rows.map(({ name, value }) => `${name}: ${value}`)).toEqual([
      'n: 20',
      'Share of l: 66.7%',
      'Share of F: 33.3%',
      'Share of the total: 20%',
    ])
    expect(total?.value).toBe('100')
    expect(surface.content({ place: -1, series: -1 }).title).toBe('F')
  })
})

describe('ink over a shade', () => {
  it.each([
    ['#217bf4', 1, '#ffffff', '#ffffff'],
    ['#217bf4', 0.4, '#ffffff', '#18181b'],
    ['#217bf4', 0.4, '#18181b', '#ffffff'],
    ['#f3d457', 0.9, '#18181b', '#18181b'],
  ])('%s at %d over %s', (color, opacity, surface, expected) => {
    expect(textColorOn(color, opacity, surface)).toBe(expected)
  })
})
