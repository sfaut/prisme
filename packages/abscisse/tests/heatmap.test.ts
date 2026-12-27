/**
 * The heatmap: its colors, its cells, its calendar, what it refuses, and its reading.
 */

import { describe, expect, it } from 'vitest'

import type { ChartSpec } from '../src/contracts/spec'
import { completeOptions } from '../src/settings/schema'
import { tonesOf } from '../src/scene/heatmap/tones'
import type { Setting } from '../src/scene/setting'
import type { ChartOptions } from '../src/contracts/options'
import { draw } from './drawing'

const SPEC: ChartSpec = {
  kind: 'heatmap',
  x: { field: 'x' },
  y: [{ field: 'n' }],
  series: { field: 's' },
}
const ROWS = [
  { x: 'a', s: 'one', n: 1 },
  { x: 'b', s: 'one', n: 3 },
  { x: 'a', s: 'two', n: 5 },
]
const tones = (values: number[], options: ChartOptions = {}) =>
  tonesOf(values, { options: completeOptions(options) } as Setting)

describe('colors', () => {
  it('go from light to full with the figures', () => {
    const { double, toneOf } = tones([0, 50, 100])
    expect(double).toBe(false)
    expect(toneOf(0).opacity).toBeCloseTo(0.12)
    expect(toneOf(100).opacity).toBe(1)
    expect(toneOf(50).opacity).toBeGreaterThan(toneOf(49).opacity - 0.001)
    expect(tones([7, 7]).toneOf(7).opacity).toBe(1)
  })

  it('part on both sides of the middle, on one scale', () => {
    const colors = ['#649ee4', '#a2d9d9', '#e9a96d']
    const { double, toneOf } = tones([-10, 20], { colors })
    expect(double).toBe(true)
    expect(toneOf(20)).toEqual({ color: '#649ee4', opacity: 1 })
    expect(toneOf(-10).color).toBe('#e9a96d')
    // Half as far from the middle as the greatest figure: half as strong.
    expect(toneOf(-10).opacity).toBeCloseTo(toneOf(10).opacity)
    expect(tones([-10, 20], { heatmap: { diverging: false } }).double).toBe(false)
  })

  it('come in as many steps as asked, and stop at the bounds given', async () => {
    const { toneOf } = tones([0, 100], { heatmap: { shades: 4 } })
    const found = new Set(Array.from({ length: 101 }, (_, value) => toneOf(value).opacity))
    expect(found.size).toBe(4)
    const { texts } = await draw(SPEC, ROWS, { heatmap: { max: 3 } })
    expect(texts).toContain('Values beyond the bounds of the colors: 1')
  })
})

describe('cells', () => {
  it('stand on the pixels, a row per series, and tell those without data', async () => {
    const { texts, surface, scene } = await draw(SPEC, ROWS)
    expect(texts).toEqual(expect.arrayContaining(['one', 'two', 'a', 'b', '1', '5', 'No data']))
    expect(surface.places).toHaveLength(4)
    expect(surface.content({ place: 2, series: -1 })).toMatchObject({
      title: 'a',
      rows: [{ name: 'two', value: '5' }],
    })
    expect(surface.content({ place: 3, series: -1 }).rows[0]?.value).toBe('No data')
    expect(scene.own?.pick(1)).toEqual({ x: 'b', series: 'one' })
    for (const place of surface.places) {
      const { x, y } = surface.beside({ place, series: -1 })
      expect(surface.find(x, y)).toEqual({ place, series: -1 })
    }
  })

  it('are as wide as high, unless they are stretched over the room', async () => {
    const sidesOf = async (stretched: boolean) => {
      const { surface } = await draw(SPEC, ROWS, { heatmap: { stretched } })
      const { box } = surface.beside({ place: 0, series: -1 })
      if (box === undefined) throw new Error('no box')
      return [box.right - box.left, box.bottom - box.top] as const
    }
    const [wide, high] = await sidesOf(false)
    expect(wide).toBeCloseTo(high)
    const [wider, higher] = await sidesOf(true)
    expect(wider).toBeGreaterThan(higher)
  })

  it('are read in four directions', async () => {
    const { surface } = await draw(SPEC, ROWS)
    const at = (place: number) => ({ place, series: -1 })
    expect(surface.move('ArrowRight', at(0))).toEqual(at(1))
    expect(surface.move('ArrowDown', at(0))).toEqual(at(2))
    expect(surface.move('ArrowUp', at(0))).toEqual(at(0))
    expect(surface.move('End', at(0))).toEqual(at(3))
  })

  it('take four forms, and their figures when they have room', async () => {
    for (const shape of ['square', 'circle', 'diamond', 'hexagon'] as const) {
      const { paths } = await draw(SPEC, ROWS, { heatmap: { shape } })
      expect(paths.every(({ attributes }) => !String(attributes.d).includes('NaN'))).toBe(true)
    }
    const { texts } = await draw(SPEC, ROWS, { valueLabels: { show: 'all' } })
    expect(texts).toContain('3')
  })

  it('draws one row without a series, and refuses several measures', async () => {
    const { surface } = await draw({ ...SPEC, series: undefined } as never, ROWS.slice(0, 2))
    expect(surface.content({ place: 0, series: -1 }).rows[0]?.name).toBe('n')
    await expect(draw({ ...SPEC, y: [{ field: 'n' }, { field: 'm' }] }, [])).rejects.toThrow('one')
  })
})

describe('calendar', () => {
  const DAYS: ChartSpec = { kind: 'heatmap', x: { field: 'd', period: 'day' }, y: [{ field: 'n' }] }
  const rows = ['2025-12-30', '2026-01-01', '2026-01-05'].map((d, n) => ({ d, n }))
  const counted = { ...DAYS, y: [{ field: 'n', compute: 'sum' }] }

  it('puts a day in the column of its week and in the row of its weekday', async () => {
    const drawn = await draw(counted, rows, { heatmap: { layout: 'calendar' } })
    expect(drawn.texts).toEqual(expect.arrayContaining(['2025', '2026']))
    const { surface } = drawn
    const spot = (place: number) => surface.beside({ place, series: -1 })
    // The days without data are there too: 30 December to 5 January.
    expect(surface.places).toHaveLength(7)
    const [first, monday] = [spot(2), spot(6)]
    expect(monday.x).toBeGreaterThan(first.x)
    // Thursday, three rows under the next Monday.
    expect(monday.y).toBeLessThan(first.y)
    expect(surface.content({ place: 2, series: -1 }).title).toBe('2026-01-01')
  })

  it('refuses series, and dates that are not days', async () => {
    const heatmap = { layout: 'calendar' as const }
    const months = { ...counted, x: { field: 'd', period: 'month' as const } }
    await expect(draw(months, rows, { heatmap })).rejects.toThrow('needs days')
    await expect(draw({ ...counted, series: { field: 'd' } }, rows, { heatmap })).rejects.toThrow(
      'no series',
    )
  })
})
