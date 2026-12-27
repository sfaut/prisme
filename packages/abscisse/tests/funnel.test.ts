/**
 * The funnel: the widths of its steps, their shares, what it refuses, and its reading.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import type { Rows } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { figuresOf } from '../src/scene/figures'
import { layout } from '../src/scene/layout'
import { type Surface, surfaceOf } from '../src/scene/surface'
import { completeSpec } from '../src/settings/spec'

const SPEC: ChartSpec = { kind: 'funnel', x: { field: 'step' }, y: [{ field: 'n' }] }

const rowsOf = (values: (number | null)[]): Rows =>
  values.map((n, index) => ({ step: `s${index + 1}`, n }))

/**
 * Prepares and draws a funnel, texts at 6 pixels a character.
 */
async function draw(
  rows: Rows,
  options: ChartOptions = {},
  size = { width: 600, height: 300 },
  direction: 'vertical' | 'horizontal' = 'vertical',
) {
  const spec = completeSpec({ ...SPEC, direction })
  const table = await dataSource(rows).read(questionOf(spec), new AbortController().signal)
  const setting = {
    spec,
    options: completeOptions(options),
    size,
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: (value: number | string, _: string, place: string) =>
      place === 'share' ? `${value}%` : String(value),
    describe: describeInEnglish,
  }
  const scene = layout(figuresOf(table, spec, asIs), setting)
  const texts = scene.shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))
  const bars = scene.shapes.filter(({ name }) => name === 'rect')
  const flows = scene.shapes.filter(({ name }) => name === 'path')
  return { scene, texts, bars, flows, surface: surfaceOf(scene, setting) as Surface }
}

describe('funnel', () => {
  it('gives each step the width of its figure, around one middle', async () => {
    const { bars } = await draw(rowsOf([100, 50, 10]))
    const widths = bars.map(({ attributes }) => Number(attributes.width))
    expect(widths[1]).toBeCloseTo((widths[0] ?? 0) / 2)
    expect(widths[2]).toBeCloseTo((widths[0] ?? 0) / 10)
    const middles = bars.map(
      ({ attributes }) => Number(attributes.x) + Number(attributes.width) / 2,
    )
    expect(middles[1]).toBeCloseTo(middles[0] ?? 0)
  })

  it('writes the shares of the first step and of the one before', async () => {
    const rows = rowsOf([100, 50, 10])
    expect((await draw(rows)).texts).toEqual(expect.arrayContaining(['100%', '50%', '10%', '20%']))
    expect((await draw(rows, { funnel: { shares: 'first' } })).texts).not.toContain('20%')
    const bare = await draw(rows, { funnel: { shares: 'none', joined: false } })
    expect(bare.texts.some((text) => text.includes('%'))).toBe(false)
    expect(bare.flows).toHaveLength(0)
  })

  it('takes a step greater than the first one for the widest', async () => {
    const { scene, bars } = await draw(rowsOf([50, 100]))
    expect(Number(bars[0]?.attributes.width)).toBeCloseTo(Number(bars[1]?.attributes.width) / 2)
    expect(scene.funnel?.[1]?.ofFirst).toBe(200)
  })

  it('has no share of 0, and counts the steps without a figure', async () => {
    const { scene, texts } = await draw(rowsOf([0, 5, null]))
    expect(scene.funnel?.map(({ ofFirst }) => ofFirst)).toEqual([null, null])
    expect(texts).toContain('Left out for want of a value: 1')
  })

  it('stays in its room, whatever the number of steps', async () => {
    const { scene, texts } = await draw(rowsOf(Array.from({ length: 80 }, (_, n) => 80 - n)))
    const { bottom = 0 } = scene.funnel?.at(-1)?.box ?? {}
    expect(bottom).toBeLessThanOrEqual(300)
    expect(texts).toContain('Hard to read: 80 categories')
  })

  it('refuses a negative figure, several figures and series', async () => {
    await expect(draw(rowsOf([5, -1]))).rejects.toThrow('"s2" has a negative value')
    const y = [{ field: 'n' }, { field: 'm' }]
    expect(() => completeSpec({ ...SPEC, y })).toThrow('a funnel follows one figure, 2 given')
    expect(() => completeSpec({ ...SPEC, series: { field: 'a' } })).toThrow(
      'a funnel has no series',
    )
  })

  it('reads a step with its shares', async () => {
    const { scene, surface } = await draw(rowsOf([100, 50, 10]))
    const { top = 0 } = scene.funnel?.[2]?.box ?? {}
    expect(surface.find(300, top + 5)).toEqual({ place: 2, series: -1 })
    const told = (place: number) =>
      surface.content({ place, series: -1 }).rows.map(({ name, value }) => `${name} ${value}`)
    expect(told(0)).toEqual(['n 100'])
    expect(told(1)).toEqual(['n 50', 'Share of s1 50%'])
    expect(told(2)).toEqual(['n 10', 'Share of s1 10%', 'Share of s2 20%'])
    expect(surface.move('ArrowDown', { place: 0, series: -1 })).toEqual({ place: 1, series: -1 })
  })

  it('goes to the right, with the same texts', async () => {
    const [rows, size] = [rowsOf([100, 50, 10]), { width: 600, height: 300 }]
    const down = await draw(rows)
    const { bars, texts, surface, scene } = await draw(rows, {}, size, 'horizontal')
    const heights = bars.map(({ attributes }) => Number(attributes.height))
    expect(heights[1]).toBeCloseTo((heights[0] ?? 0) / 2)
    expect(new Set(bars.map(({ attributes }) => attributes.width)).size).toBe(1)
    expect(texts.toSorted()).toEqual(down.texts.toSorted())
    expect(surface.orientation).toBe('horizontal')
    const { left = 0 } = scene.funnel?.[1]?.box ?? {}
    expect(surface.find(left + 5, 20)).toEqual({ place: 1, series: -1 })
  })

  it.each([
    [600, 300, 80],
    [120, 80, 5],
    [900, 300, 2],
  ])('stays in %i × %i to the right, with %i steps', async (width, height, count) => {
    const rows = rowsOf(Array.from({ length: count }, (_, n) => 1000 * (count - n)))
    const { scene } = await draw(rows, {}, { width, height }, 'horizontal')
    for (const { mark } of scene.funnel ?? []) {
      expect(mark.left).toBeGreaterThanOrEqual(-0.01)
      expect(mark.right).toBeLessThanOrEqual(width + 0.01)
      expect(mark.bottom).toBeLessThanOrEqual(height)
    }
  })
})
