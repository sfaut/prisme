/**
 * What `format` is told of a value, and what is written without it: the days of the week have their
 * names wherever they stand.
 */

import { describe, expect, it, vi } from 'vitest'

import { asIs } from '../src/chart/defaults'
import type { ValueFormat } from '../src/contracts/chart'
import { completeSpec } from '../src/settings/spec'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { dataSource } from '../src/data/dataSource'
import { completeOptions } from '../src/settings/schema'
import { figuresOf } from '../src/scene/figures'
import { layout } from '../src/scene/layout'
import { describeInEnglish } from '../src/messages'
import type { Shape } from '../src/scene/shapes'
import { PAGE } from '../src/draw/theme'

const DAY = { field: 'sold_at', part: 'day-of-week' } as const
const SHELF = { field: 'shelf' }
const COUNT = { field: 'sold_at', compute: 'count' }

/**
 * Three weeks of sales, four shelves.
 */
const ROWS = Array.from({ length: 84 }, (_, index) => ({
  sold_at: `2026-03-${String((index % 21) + 2).padStart(2, '0')}`,
  shelf: ['a', 'b', 'c', 'd'][index % 4] as string,
}))

async function drawn(given: ChartSpec, format: ValueFormat = asIs) {
  const spec = completeSpec(given)
  const table = await dataSource(ROWS).read(questionOf(spec), new AbortController().signal)
  const scene = layout(figuresOf(table, spec, format), {
    spec,
    options: completeOptions({ legend: { place: 'top' } }),
    size: { width: 900, height: 500 },
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format,
    describe: describeInEnglish,
  })
  const texts = (shapes: readonly Shape[]): string[] =>
    shapes.flatMap(({ text, children = [] }) => [...(text ? [text] : []), ...texts(children)])
  return { texts: texts(scene.shapes), series: scene.series }
}

describe('format', () => {
  it.each<[string, ChartSpec]>([
    ['bar', { kind: 'bar', x: DAY, y: [COUNT] }],
    ['bar', { kind: 'bar', x: DAY, y: [COUNT], direction: 'horizontal' }],
    ['line', { kind: 'line', x: DAY, y: [COUNT] }],
    ['pie', { kind: 'pie', x: DAY, y: [COUNT] }],
    ['radar', { kind: 'radar', x: DAY, y: [COUNT] }],
    ['funnel', { kind: 'funnel', x: DAY, y: [COUNT] }],
    ['unit', { kind: 'unit', x: DAY, y: [COUNT] }],
    ['heatmap', { kind: 'heatmap', x: DAY, y: [COUNT], series: SHELF }],
    ['heatmap', { kind: 'heatmap', x: SHELF, y: [COUNT], series: DAY }],
    ['bar', { kind: 'bar', x: SHELF, y: [COUNT], series: DAY }],
    ['ranking', { kind: 'ranking', y: [COUNT], series: DAY }],
    ['sankey', { kind: 'sankey', x: SHELF, y: [COUNT], series: DAY }],
  ])('names the days of the week in a %s', async (_, spec) => {
    const { texts } = await drawn(spec)
    expect(texts.filter((text) => /^\W*(Mon|Tue|Wed)\b/.test(text)).length).toBeGreaterThan(0)
  })

  it('keeps the name in the data of what it shows by another', async () => {
    const { series } = await drawn({ kind: 'bar', x: SHELF, y: [COUNT], series: DAY })
    expect(series.find(({ label }) => label === 'Mon')?.name).toBe('1')
    const { series: parts } = await drawn({ kind: 'unit', x: DAY, y: [COUNT] })
    expect(parts.find(({ label }) => label === 'Mon')?.name).toBe('1')
  })

  it('is told the part of a date, never for a figure of the same column', async () => {
    const format = vi.fn<ValueFormat>(asIs)
    await drawn({ kind: 'bar', x: DAY, y: [COUNT] }, format)
    const told = format.mock.calls.filter(([, , , part]) => part !== undefined)
    expect(told.length).toBeGreaterThan(0)
    expect(told.every(([value]) => Number(value) >= 1 && Number(value) <= 7)).toBe(true)
    // The axis of the figures.
    expect(format.mock.calls.some(([, , place, part]) => place === 'axis' && !part)).toBe(true)
  })
})
