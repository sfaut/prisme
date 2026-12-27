/**
 * The gauge: its bounds, its arcs, its zones, its rings, what it refuses, and its reading.
 */

import { describe, expect, it } from 'vitest'

import type { ChartOptions, Size } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { polar, traceArc } from '../src/scene/arc'
import { roundUp } from '../src/scene/gauge/dial'
import { draw } from './drawing'

const ONE: ChartSpec = { kind: 'gauge', y: [{ field: 'load' }] }
const RINGS: ChartSpec = { ...ONE, x: { field: 'shelf' } }
const SHELVES = [
  { shelf: 'a', load: 80 },
  { shelf: 'b', load: 20 },
]
const one = (load: number | null, options?: ChartOptions, size?: Size) =>
  draw(ONE, [{ load }], options, size)

describe('gauge', () => {
  it('turns from the top, clockwise', () => {
    const { x, y } = polar({ x: 0, y: 0 }, 10, 90)
    expect([x, y].map(Math.round)).toEqual([10, -0])
    expect(traceArc({ x: 0, y: 0 }, 10, 0, 90)).toBe('M0,-10A10,10 0 0 1 10,0')
    // SVG draws nothing between two ends that meet.
    expect(traceArc({ x: 0, y: 0 }, 10, 0, 360).match(/A/g)).toHaveLength(2)
  })

  it('ends its dial at a round number, or at the bound given', async () => {
    expect([67, 100, 101, 0.3, 2400].map(roundUp)).toEqual([100, 100, 200, 0.5, 2500])
    expect((await one(130)).texts).toEqual(expect.arrayContaining(['0', '200', '130', 'load']))
    expect((await one(130, { gauge: { max: 150 } })).texts).toContain('150')
    expect((await one(0)).texts).toContain('1')
    expect((await one(-5, { gauge: { min: -10 } })).texts).toEqual(
      expect.arrayContaining(['-10', '0', '-5']),
    )
    await expect(one(5, { gauge: { min: 10, max: 10 } })).rejects.toThrow('greatest value above')
  })

  it('draws a figure beyond the dial at its bound, and tells it', async () => {
    const beyond = await one(120, { gauge: { max: 100 } })
    const [dial, arc] = beyond.paths.map(({ attributes }) => attributes.d)
    expect(arc).toBe(dial)
    expect(beyond.texts).toContain('Values beyond the bounds of the dial: 1')
    expect(beyond.texts).toContain('120')
  })

  it('takes the color of the zone that starts at the figure', async () => {
    const zones = [
      { from: 0, to: 50, color: '#00aa00', label: 'low' },
      { from: 50, to: 100, color: '#aa0000', label: 'high' },
    ]
    const { paths, surface } = await one(50, { gauge: { zones } })
    // The dial ends with its zones: 50 is at the middle.
    expect(paths.at(-1)?.attributes.stroke).toBe('#aa0000')
    expect(surface.content({ place: 0, series: -1 }).rows[0]).toMatchObject({
      name: 'high',
      value: '50',
    })
  })

  it('keeps room for the figure of a needle and for its name, whatever the size', async () => {
    const options = { gauge: { shape: 'needle', sweep: 180, max: 100 } } as const
    for (const size of [
      { width: 240, height: 150 },
      { width: 480, height: 270 },
      { width: 900, height: 600 },
    ]) {
      const { shapes } = await one(50, options, size)
      const lowest = Math.max(...shapes.map(({ attributes: { y } }) => Number(y ?? 0)))
      expect(lowest).toBeLessThanOrEqual(size.height - 2)
    }
  })

  it('points a needle at one figure alone', async () => {
    const { shapes } = await one(50, { gauge: { shape: 'needle', max: 100 } })
    expect(shapes.filter(({ name }) => name === 'circle')).toHaveLength(2)
    await expect(draw(RINGS, SHELVES, { gauge: { shape: 'needle' } })).rejects.toThrow('needle')
  })

  it('draws a ring per value of X, or per measure', async () => {
    const { texts, surface, scene } = await draw(RINGS, SHELVES, { gauge: { max: 100 } })
    expect(texts).toEqual(expect.arrayContaining(['a  80', 'b  20']))
    expect(surface.places).toEqual([0, 1])
    expect(scene.own?.pick(1)).toEqual({ x: 'b' })
    expect(scene.series.map(({ name }) => name)).toEqual(['a', 'b'])
    const measures = { kind: 'gauge' as const, y: [{ field: 'r' }, { field: 'w' }] }
    const several = await draw(measures, [{ r: 3, w: 4 }], { gauge: { sweep: 180 } })
    // Without room for the names at the start of the rings, the legend has them.
    expect(several.texts).toEqual(expect.arrayContaining(['r', 'w', '0', '5']))
    await expect(draw({ ...measures, x: { field: 'r' } }, [{ r: 3, w: 4 }])).rejects.toThrow('both')
    await expect(draw({ ...ONE, series: { field: 'a' } }, [])).rejects.toThrow('no series')
  })

  it('finds a ring under the pointer, and nothing in the part left empty', async () => {
    const { surface } = await draw(RINGS, SHELVES, { gauge: { max: 100 } })
    const { x, y } = surface.beside({ place: 1, series: -1 })
    expect(surface.find(x, y)).toEqual({ place: 1, series: -1 })
    expect(surface.find(5, 5)).toBeNull()
    expect(surface.move('ArrowDown', { place: 0, series: -1 })).toEqual({ place: 1, series: -1 })
  })

  it('counts a figure that is missing', async () => {
    const { texts } = await draw(RINGS, [...SHELVES, { shelf: 'c', load: null }])
    expect(texts).toContain('Left out for want of a value: 1')
  })
})
