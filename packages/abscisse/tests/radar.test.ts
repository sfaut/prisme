/**
 * The radar: its spokes, its axis, its outlines cut where a figure is missing, and its reading.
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

const SPEC: ChartSpec = {
  kind: 'radar',
  x: { field: 'skill' },
  y: [{ field: 'n' }],
  series: { field: 'who' },
}

const rowsOf = (who: string, values: (number | null)[]): Rows =>
  values.map((n, index) => ({ who, skill: 'abcdefgh'[index] ?? '', n }))

/**
 * Prepares and draws a radar, texts at 6 pixels a character.
 */
async function draw(rows: Rows, options: ChartOptions = {}, given = SPEC) {
  const spec = completeSpec(given)
  const table = await dataSource(rows).read(questionOf(spec), new AbortController().signal)
  const setting = {
    spec,
    options: completeOptions(options),
    size: { width: 600, height: 300 },
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: (value: number | string) => String(value),
    describe: describeInEnglish,
  }
  const scene = layout(figuresOf(table, spec, asIs), setting)
  const texts = scene.shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))
  const areas = scene.shapes.filter(({ attributes }) => 'fill-opacity' in attributes)
  const lines = scene.shapes.filter(({ attributes }) => attributes['stroke-width'] === 2)
  return { scene, texts, areas, lines, surface: surfaceOf(scene, setting) as Surface }
}

const TWO = [...rowsOf('x', [10, 5, 10, 5]), ...rowsOf('y', [2, 4, 6, 8])]

describe('radar', () => {
  it('puts the first value at the top, then goes clockwise', async () => {
    const { scene, texts } = await draw(rowsOf('x', [10, 10, 10, 10]))
    const { center = { x: 0, y: 0 }, radius = 0 } = scene.radar ?? {}
    const [top, right, bottom, left] = scene.spots
    expect(top?.y).toBeCloseTo(center.y - radius)
    expect(right?.x).toBeCloseTo(center.x + radius)
    expect(bottom?.y).toBeCloseTo(center.y + radius)
    expect(left?.x).toBeCloseTo(center.x - radius)
    expect(texts).toEqual(expect.arrayContaining(['a', 'b', 'c', 'd', '10']))
  })

  it('starts from 0 at the center, unless a bound says otherwise', async () => {
    const { scene } = await draw(rowsOf('x', [10, 5, 10, 5]))
    const { center = { x: 0, y: 0 }, radius = 0 } = scene.radar ?? {}
    expect((scene.spots[1]?.x ?? 0) - center.x).toBeCloseTo(radius / 2)
    const bounded = await draw(rowsOf('x', [10, 5, 10, 5]), { axes: { y: { min: 5 } } })
    expect(bounded.scene.spots[1]?.x).toBeCloseTo(bounded.scene.radar?.center.x ?? 0)
    const cut = await draw(rowsOf('x', [10, 5, 10, 5]), { axes: { y: { max: 8 } } })
    expect(cut.texts).toContain('Values beyond the bounds of the axes: 2')
  })

  it('stays in its room with its names', async () => {
    const names = ['a long name on the top', 'a long name at the right', 'c', 'another long one']
    const rows = names.map((skill) => ({ who: 'x', skill, n: 1 }))
    const { scene } = await draw(rows)
    for (const { text, attributes } of scene.shapes) {
      if (text === undefined) continue
      const { x, 'text-anchor': anchor } = attributes as { x: number; 'text-anchor': string }
      const width = text.length * 6
      const left = anchor === 'middle' ? x - width / 2 : anchor === 'end' ? x - width : x
      expect(left).toBeGreaterThanOrEqual(-0.01)
      expect(left + width).toBeLessThanOrEqual(600.01)
    }
  })

  it('cuts, joins or dashes where a figure is missing', async () => {
    const rows = rowsOf('x', [10, 5, null, 5, 8])
    const cut = await draw(rows)
    expect(cut.areas).toHaveLength(0)
    expect(cut.lines.map(({ attributes }) => String(attributes.d).match(/M/g)?.length)).toEqual([3])
    const joined = await draw(rows, { radar: { missing: 'join' } })
    expect(joined.areas).toHaveLength(1)
    const dashed = await draw(rows, { radar: { missing: 'dashed' } })
    expect(dashed.lines.map(({ attributes }) => attributes['stroke-dasharray'])).toEqual([
      undefined,
      '2 6',
    ])
    expect((await draw(rows, { radar: { missing: 'zero' } })).scene.spots).toHaveLength(5)
  })

  it('needs three values of X', async () => {
    await expect(draw(rowsOf('x', [1, 2]))).rejects.toThrow('a radar needs three values of X')
  })

  it('tells the slices of dates covered in part', async () => {
    const rows = ['2026-01-10', '2026-02-01', '2026-03-31'].map((day) => ({ day, n: 1 }))
    const { texts } = await draw(
      rows,
      {},
      {
        kind: 'radar',
        x: { field: 'day', period: 'month' },
        y: [{ field: 'n', compute: 'sum' }],
      },
    )
    expect(texts).toContain('Incomplete: 2026-01')
  })
})

describe('reading of a radar', () => {
  it('finds the spoke by its direction, and the nearest series', async () => {
    const { scene, surface } = await draw(TWO)
    const { center = { x: 0, y: 0 }, radius = 0 } = scene.radar ?? {}
    expect(surface.find(center.x + radius * 0.9, center.y + 5)).toEqual({ place: 1, series: 0 })
    expect(surface.find(center.x - radius * 0.8, center.y - 3)).toEqual({ place: 3, series: 1 })
    expect(surface.find(center.x + radius + 40, center.y)).toBeNull()
    expect(surface.content({ place: 1, series: 0 })).toMatchObject({
      title: 'b',
      rows: [
        { name: 'x', value: '5', pointed: true },
        { name: 'y', value: '4', pointed: false },
      ],
    })
  })

  it('goes around with the arrows', async () => {
    const { surface } = await draw(TWO)
    expect(surface.places).toEqual([0, 1, 2, 3])
    expect(surface.move('ArrowRight', { place: 0, series: -1 })).toEqual({ place: 1, series: -1 })
    expect(surface.guides({ place: 2, series: -1 }, 0, 0).over).toHaveLength(2)
  })
})
