/**
 * The ranking: ranks shared by equal values, a podium without periods, lines along them, and what
 * their reading says.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import type { Rows } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { figuresOf, isEmpty } from '../src/scene/figures'
import { layout } from '../src/scene/layout'
import type { RankingModel } from '../src/scene/ranking/standings'
import { type Surface, surfaceOf } from '../src/scene/surface'
import { completeSpec } from '../src/settings/spec'

const PODIUM: ChartSpec = { kind: 'ranking', y: [{ field: 'n' }], series: { field: 'who' } }
const BUMP: ChartSpec = { ...PODIUM, x: { field: 'year' } }

const rowsOf = (values: Record<string, number | null>, year = ''): Rows =>
  Object.entries(values).map(([who, n]) => ({ year, who, n }))

const YEARS: Rows = [
  ...rowsOf({ a: 9, b: 8, c: 7, d: 1 }, '2024'),
  ...rowsOf({ a: 1, b: 8, c: 9, d: 7 }, '2025'),
  ...rowsOf({ a: 9, b: 8, c: 1, d: 7 }, '2026'),
]

/**
 * Prepares and draws a ranking, texts at 6 pixels a character.
 */
async function draw(
  given: ChartSpec,
  rows: Rows,
  options: ChartOptions = {},
  size = { width: 600, height: 300 },
) {
  const spec = completeSpec(given)
  const table = await dataSource(rows).read(questionOf(spec), new AbortController().signal)
  const model = figuresOf(table, spec, asIs) as RankingModel
  const setting = {
    spec,
    options: completeOptions(options),
    size,
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: (value: number | string) => String(value),
    describe: describeInEnglish,
  }
  const scene = layout(model, setting)
  const texts = scene.shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))
  return { model, scene, texts, surface: surfaceOf(scene, setting) as Surface }
}

describe('ranking', () => {
  it('are shared by equal values, and counted by the next one', async () => {
    const { model } = await draw(PODIUM, rowsOf({ a: 5, b: 9, c: 9, d: null, e: 1 }))
    expect(model.ranks).toEqual([[3], [1], [1], [null], [4]])
    expect(model.rows).toEqual([[3], [1], [2], [null], [4]])
  })

  it('start from the lowest value when it is the best', async () => {
    const { model } = await draw({ ...PODIUM, best: 'lowest' }, rowsOf({ a: 5, b: 9, c: 1 }))
    expect(model.ranks).toEqual([[2], [3], [1]])
  })

  it('keep two equal ones in the order of the period before', async () => {
    const rows = [...rowsOf({ a: 1, b: 2 }, '2024'), ...rowsOf({ a: 5, b: 5 }, '2025')]
    const { model } = await draw(BUMP, rows)
    expect(model.ranks).toEqual([
      [2, 1],
      [1, 1],
    ])
    expect(model.rows).toEqual([
      [2, 2],
      [1, 1],
    ])
  })

  it('are empty without a figure', async () => {
    const { model } = await draw(PODIUM, rowsOf({ a: null }))
    expect(isEmpty(model)).toBe(true)
  })

  it('refuse two figures', () => {
    const y = [{ field: 'n' }, { field: 'm' }]
    expect(() => completeSpec({ ...PODIUM, y })).toThrow('a ranking follows one figure, 2 given')
  })
})

describe('podium', () => {
  it('puts the first one in the middle, on the highest step', async () => {
    const { scene } = await draw(PODIUM, rowsOf({ a: 5, b: 9, c: 7 }))
    const steps = scene.podium ?? []
    expect(steps.map(({ name }) => name)).toEqual(['c', 'b', 'a'])
    const tops = steps.map(({ box }) => box.top)
    expect(tops[1]).toBeLessThan(tops[0] ?? 0)
    expect(tops[0]).toBeLessThan(tops[2] ?? 0)
  })

  it('gives two equal ones the same height', async () => {
    const { scene } = await draw(PODIUM, rowsOf({ a: 9, b: 9, c: 7 }))
    const [second, first] = scene.podium ?? []
    expect(second?.rank).toBe(1)
    expect(second?.box.top).toBe(first?.box.top)
  })

  it('counts those without room, and those without a value', async () => {
    const many = Object.fromEntries(Array.from({ length: 40 }, (_, index) => [`n${index}`, index]))
    const { scene, texts } = await draw(PODIUM, rowsOf({ ...many, none: null }))
    const drawn = scene.podium?.length ?? 0
    expect(texts).toContain(`and ${40 - drawn} more`)
    expect(texts).toContain('Left out for want of a value: 1')
  })

  it('writes the gap with the first when it is asked', async () => {
    const rows = rowsOf({ a: 0.3, b: 0.1 })
    expect((await draw(PODIUM, rows)).texts).toContain('0.1')
    const { texts, surface } = await draw(PODIUM, rows, { ranking: { difference: true } })
    expect(texts).toContain('0.1 (−0.2)')
    expect(surface.content({ place: 0, series: -1 }).rows.at(-1)).toMatchObject({
      name: 'Difference with the first',
      value: '−0.2',
    })
  })

  it('becomes lines in a narrow frame', async () => {
    const size = { width: 300, height: 300 }
    const { scene } = await draw(PODIUM, rowsOf({ a: 5, b: 9, c: 7, d: 1 }), {}, size)
    expect(scene.podium?.map(({ name }) => name)).toEqual(['b', 'c', 'a', 'd'])
    expect(scene.podium?.every(({ box }) => box.right - box.left === 300)).toBe(true)
  })

  it.each([
    [300, 60],
    [600, 60],
    [600, 130],
    [40, 40],
  ])('stays in a frame of %i × %i', async (width, height) => {
    const rows = rowsOf({ a: 5, b: 9, c: 7, d: 1, e: 2, f: 3, g: 4 })
    const { scene } = await draw(PODIUM, rows, {}, { width, height })
    expect(JSON.stringify(scene.shapes)).not.toMatch(/NaN|null|Infinity/)
    const steps = (scene.podium ?? []).slice(3)
    expect(Math.max(0, ...steps.map(({ box }) => box.bottom))).toBeLessThanOrEqual(height)
  })

  it('is read down the ranks', async () => {
    const { surface } = await draw(PODIUM, rowsOf({ a: 5, b: 9, c: 7, d: 1 }))
    const names: string[] = []
    let reading = surface.move('ArrowDown', null)
    for (let step = 0; step < 4; step += 1) {
      names.push(reading === null ? '' : surface.content(reading).title)
      reading = surface.move('ArrowDown', reading)
    }
    expect(names).toEqual(['1. b', '2. c', '3. a', '4. d'])
  })
})

describe('ranks along the periods', () => {
  it('put the first one at the top, and name both ends', async () => {
    const { scene, texts } = await draw(BUMP, YEARS)
    expect(scene.plot?.heightOf(0, 0)).toBeLessThan(scene.plot?.heightOf(1, 0) ?? 0)
    for (const name of ['a', 'b', 'c', 'd']) {
      expect(texts.filter((text) => text === name)).toHaveLength(2)
    }
    const end = await draw(BUMP, YEARS, { ranking: { names: 'end' } })
    expect(end.texts.filter((text) => text === 'a')).toHaveLength(1)
  })

  it('leave out the others, and join by a dotted line one that comes back', async () => {
    const { scene } = await draw(BUMP, YEARS, { ranking: { maxRanks: 3 } })
    const { plot } = scene
    expect(plot?.heightOf(0, 1)).toBeNull()
    expect(plot?.rankOf?.(0, 1)).toBe(4)
    const dotted = scene.shapes.filter(({ attributes }) => 'stroke-dasharray' in attributes)
    expect(dotted).toHaveLength(1)
  })

  it('tell the ranks and the values, the first one first', async () => {
    const { surface } = await draw(BUMP, YEARS)
    const { title, rows } = surface.content({ place: 1, series: 2 })
    expect(title).toBe('2025')
    expect(rows.map(({ name, value }) => `${name} ${value}`)).toEqual([
      '1. c 9',
      '2. b 8',
      '3. d 7',
      '4. a 1',
    ])
    expect(rows[0]?.pointed).toBe(true)
  })

  it('go down the ranks with the keyboard', async () => {
    const { surface } = await draw(BUMP, YEARS)
    expect(surface.move('ArrowDown', { place: 1, series: 2 })?.series).toBe(1)
    expect(surface.move('ArrowRight', { place: 1, series: 2 })).toEqual({ place: 2, series: 2 })
  })

  it('draw one period, and many in little room', async () => {
    const one = await draw(BUMP, YEARS.slice(0, 4))
    expect(JSON.stringify(one.scene.shapes)).not.toMatch(/NaN|null/)
    const years = Array.from({ length: 200 }, (_, index) =>
      rowsOf({ a: index, b: 100 }, `${index}`),
    )
    const many = await draw(BUMP, years.flat(), {}, { width: 200, height: 80 })
    expect(JSON.stringify(many.scene.shapes)).not.toMatch(/NaN|null/)
  })
})

describe('lines of the ranks', () => {
  it('are as thick as asked', async () => {
    const { scene } = await draw(BUMP, YEARS, { ranking: { width: 6 } })
    const widths = scene.shapes
      .filter(({ name }) => name === 'path')
      .map(({ attributes }) => attributes['stroke-width'])
    expect(new Set(widths)).toEqual(new Set([6]))
  })

  it('make the others lighter while one is read, unless refused', async () => {
    const veiled = async (faded: boolean, series: number) => {
      const { surface } = await draw(BUMP, YEARS, { ranking: { faded } })
      return surface.guides({ place: 0, series }, 0, 0).over.some(({ name }) => name === 'rect')
    }
    expect(await veiled(true, 1)).toBe(true)
    expect(await veiled(true, -1)).toBe(false)
    expect(await veiled(false, 1)).toBe(false)
  })

  it('keep the names of the one that is read', async () => {
    const { surface } = await draw(BUMP, YEARS)
    const { over } = surface.guides({ place: 0, series: 1 }, 0, 0)
    expect(over.filter(({ text }) => text === 'b')).toHaveLength(2)
  })
})
