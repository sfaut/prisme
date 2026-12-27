/**
 * The units: what a mark stands for, the arrangements, the outlines and the images, what they
 * refuse, and their reading.
 */

import { describe, expect, it } from 'vitest'

import type { Rows } from '../src/contracts/data'
import type { ChartOptions, UnitOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import type { Point } from '../src/scene/arc'
import { linesOf, OUTLINES, turned } from '../src/scene/unit/outline'
import { inOutline, inSeats } from '../src/scene/unit/places'
import { completeOptions } from '../src/settings/schema'
import { draw } from './drawing'
import { sales } from './helpers'

const SPEC: ChartSpec = { kind: 'unit', x: { field: 'k' }, y: [{ field: 'n' }] }
const rowsOf = (values: (number | null)[]): Rows =>
  values.map((n, index) => ({ k: `k${index + 1}`, n }))
const units = (values: (number | null)[], options: UnitOptions = {}, more: ChartOptions = {}) =>
  draw(SPEC, rowsOf(values), { unit: options, ...more })

/**
 * Marks of each path of circles or squares.
 */
const countsOf = ({ paths }: Awaited<ReturnType<typeof draw>>) =>
  paths.map(({ attributes }) => String(attributes.d).match(/M/g)?.length ?? 0)

const ROOM = { left: 0, right: 400, top: 0, bottom: 300 }
const nearest = (points: readonly Point[]) =>
  Math.min(
    ...points.flatMap((a, index) =>
      points.slice(index + 1).map((b) => Math.hypot(a.x - b.x, a.y - b.y)),
    ),
  )

describe('value of a mark', () => {
  it('draws one mark per unit, then a round number for many, which it tells', async () => {
    expect(countsOf(await units([12, 5]))).toEqual([12, 5])
    const many = await units([9600, 4100, 1700, 600])
    expect(countsOf(many)).toEqual([192, 82, 34, 12])
    expect(many.texts).toContain('1 mark = 50')
    expect(countsOf(await units([100, 60], { perMark: 20 }))).toEqual([5, 3])
  })

  it('shares a hundred marks exactly, a small part keeping one', async () => {
    expect(countsOf(await units([1, 1, 1], { by: 'share' }))).toEqual([34, 33, 33])
    const small = countsOf(await units([999, 1], { by: 'share' }))
    expect(small).toEqual([99, 1])
    expect(countsOf(await units([3, 1], { by: 'share', marks: 25 }))).toEqual([19, 6])
  })

  it('completes a whole in gray, and refuses parts greater than it', async () => {
    const { surface, scene } = await units([30], { by: 'share', whole: 120 })
    expect(surface.content({ place: 1, series: -1 })).toMatchObject({
      title: 'Rest',
      rows: [{ value: '90' }, { value: '75%' }],
    })
    // No row stands for it.
    const { x, y } = surface.beside({ place: 1, series: -1 })
    expect(surface.find(x, y)?.place).toBe(1)
    expect(surface.pick(x, y)).toBeNull()
    expect(scene.own?.pick(0)).toEqual({ x: 'k1' })
    await expect(units([30], { whole: 20 })).rejects.toThrow('more than the whole')
  })

  it('refuses a negative figure and too many marks, and counts what is missing', async () => {
    await expect(units([3, -1])).rejects.toThrow('"k2" has a negative value')
    await expect(units([9000], { perMark: 1 })).rejects.toThrow('at most 5000')
    expect((await units([3, null])).texts).toContain('Left out for want of a value: 1')
    expect(countsOf(await units([0, 0]))).toEqual([])
  })
})

describe('arrangements', () => {
  it.each([1, 2, 7, 100, 377])('seats %i marks around, without two on one another', (count) => {
    for (const [sweep, hole, rows] of [
      [360, 0.18, null],
      [180, 0.36, null],
      [240, 0, null],
      [180, 0.36, 5],
    ] as const) {
      const how = { sweep, hole, rows, rotation: 20, fill: 'right' } as const
      const { points, pitch } = inSeats(count, ROOM, how)
      expect(points).toHaveLength(count)
      if (count > 2) expect(nearest(points)).toBeGreaterThan(pitch * 0.75)
      // The marks are whole inside the room.
      const half = pitch / 2 - 1e-6
      for (const { x, y } of points) {
        expect(x >= half && x <= 400 - half && y >= half && y <= 300 - half).toBe(true)
      }
    }
  })

  it.each(Object.entries(OUTLINES))('fills the outline %s with the exact count', (_, path) => {
    for (const count of [1, 10, 100, 377]) {
      for (const even of [true, false]) {
        const { points } = inOutline(count, linesOf(path), [0, 0, 100, 100], ROOM, 'down', even)
        expect(points).toHaveLength(count)
      }
    }
  })

  it('opens the hole, limits the rows and orders the seats as asked', () => {
    const seats = { sweep: 360, hole: 0.5, rows: null, rotation: 0, fill: 'right' } as const
    const away = ({ x, y }: Point) => Math.hypot(x - 200, y - 150)
    const { points, pitch } = inSeats(200, ROOM, seats)
    expect(Math.min(...points.map(away))).toBeGreaterThanOrEqual(75 - pitch)
    const rows = inSeats(200, ROOM, { ...seats, rows: 3 }).points.map((one) => away(one).toFixed(1))
    expect(new Set(rows).size).toBe(3)
    const inner = inSeats(200, ROOM, { ...seats, fill: 'up' }).points.map(away)
    expect(inner[0]).toBeLessThan(inner.at(-1) ?? 0)
  })

  it('turns an outline inside its own box', () => {
    const { lines, box } = turned(linesOf('M0 0H20V10H0Z'), [0, 0, 20, 10], 90)
    expect(box.map(Math.round)).toEqual([-10, 0, 10, 20])
    expect(lines[0]).toHaveLength(4)
  })

  it('puts the groups on several lines, and leaves the names out', async () => {
    const values = [9, 9, 9, 9]
    const drawn = await units(values, { layout: 'groups', partsPerRow: 2, names: false })
    const tops = drawn.surface.places.map((place) => drawn.surface.beside({ place, series: -1 }).y)
    expect(new Set(tops.map(Math.round)).size).toBe(2)
    expect(drawn.texts).not.toContain('9')
    const columns = await units([9, 4], { layout: 'columns', marksPerRow: 3 })
    expect(countsOf(columns)).toEqual([9, 4])
  })

  it('covers every mark with the veil, but for the part read and its texts', async () => {
    const { surface } = await units([74, 41, 98], { layout: 'groups' })
    const names = surface
      .guides({ place: 1, series: -1 }, 0, 0)
      .over.flatMap(({ text }) => text ?? [])
    expect(names).toEqual(['k2', '41'])
    const seats = await units([74, 41, 98], { layout: 'half-circle' })
    const [veil] = seats.surface.guides({ place: 0, series: -1 }, 0, 0).over
    const {
      x = 0,
      y = 0,
      width = 0,
      height = 0,
    } = (veil?.attributes ?? {}) as Record<string, number>
    for (const place of seats.surface.places) {
      const { box } = seats.surface.beside({ place, series: -1 })
      expect(box !== undefined && box.left >= x && box.top >= y).toBe(true)
      expect((box?.right ?? 0) <= x + width && (box?.bottom ?? 0) <= y + height).toBe(true)
    }
  })

  it('leaves the hole of an outline empty', () => {
    const ring = linesOf('M0 0H90V90H0ZM30 30V60H60V30Z')
    const { points } = inOutline(200, ring, [0, 0, 90, 90], { ...ROOM, right: 300 }, 'down', false)
    expect(points.some(({ x, y }) => x > 110 && x < 190 && y > 110 && y < 190)).toBe(false)
  })

  it('puts each part apart, its name and its figure under it', async () => {
    for (const layout of ['groups', 'columns'] as const) {
      const drawn = await units([12, 5], { layout }, { legend: { place: 'none' } })
      expect(drawn.texts).toEqual(['k1', '12', 'k2', '5'])
      expect(countsOf(drawn)).toEqual([12, 5])
    }
  })

  it('draws one waffle per period, in shares or in values', async () => {
    const spec: ChartSpec = {
      kind: 'unit',
      x: { field: 'sold_at', period: 'month' },
      y: [{ field: 'amount', compute: 'sum' }],
      series: { field: 'country' },
    }
    const shares = await draw(spec, sales, { unit: { shape: 'square', by: 'share' } })
    // January: 160 and 105 of 265; February: 145 and 90 of 235.
    expect(countsOf(shares)).toEqual([60, 40, 62, 38])
    expect(shares.texts).toEqual(expect.arrayContaining(['France', 'Belgique', '2026-01']))
    expect(shares.scene.own?.pick(3)).toEqual({ x: '2026-02', series: 'Belgique' })
    const values = await draw(spec, sales, { unit: { shape: 'square', perMark: 10 } })
    expect(countsOf(values).reduce((a, b) => a + b, 0)).toBe(27 + 24)
  })

  it('keeps the squares on the pixels, with the same gaps', async () => {
    const { paths } = await units([60, 40], { shape: 'square', marksPerRow: 10 })
    const xs = paths.flatMap(({ attributes }) =>
      [...String(attributes.d).matchAll(/M([\d.]+),/g)].map(([, x]) => Number(x)),
    )
    const steps = [...new Set(xs)].toSorted((a, b) => a - b)
    expect(steps.every(Number.isInteger)).toBe(true)
    expect(new Set(steps.slice(1).map((x, index) => x - (steps[index] ?? 0))).size).toBe(1)
  })
})

describe('marks', () => {
  it('reads the commands of a path', () => {
    const square = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ]
    expect(linesOf('M0 0H10V10H0Z')).toEqual([square])
    expect(linesOf('m0,0 10,0 0,10-10,0z')).toEqual([square])
    // An arc from a side of a circle to the other passes at its top.
    const [half = []] = linesOf('M0 10A10 10 0 0120 10Z')
    expect(Math.min(...half.map(({ y }) => y))).toBeCloseTo(0)
    expect(half.at(-1)).toEqual({ x: 20, y: 10 })
    const [curve = []] = linesOf('M0 0Q10 20 20 0T40 0Z')
    expect(Math.min(...curve.map(({ y }) => y))).toBeCloseTo(-10)
  })

  it.each(['', 'L0 0', 'M0 0L', 'M0 0 5', 'M0 0Lx y', 'M0 0L1 1'])(
    'refuses the path "%s"',
    async (path) => {
      expect(() => linesOf(path)).toThrow('cannot be read')
      await expect(units([3], { shape: { path } })).rejects.toThrow('cannot be read')
    },
  )

  it('repeats an outline or an image, the image filled with the color of its part', async () => {
    const outline = await units([3, 2], { shape: 'heart' })
    expect(outline.paths).toHaveLength(5)
    const image = 'data:image/png;base64,AAAA'
    const tinted = await units([3, 2], { shape: { image } })
    const named = (name: string) => tinted.shapes.filter((shape) => shape.name === name)
    expect(named('image')).toHaveLength(5)
    const names = named('mask').map(({ attributes }) => attributes.id)
    expect(new Set(names).size).toBe(2)
    const plain = await units([3, 2], { shape: { image, tinted: false } })
    expect(plain.shapes.some(({ name }) => name === 'mask')).toBe(false)
  })

  it('accepts the addresses of images alone', () => {
    const read = (image: string) => completeOptions({ unit: { shape: { image } } }).unit.shape
    for (const image of ['https://a.example/b.svg', '/b.png', 'icons/b.png', 'data:image/png;,']) {
      expect(read(image)).toEqual({ image, tinted: true })
    }
    for (const image of ['', 'javascript:alert(1)', 'data:text/html,x', 'file:///c:/b.png']) {
      expect(() => read(image)).toThrow('options.unit.shape.image')
    }
    const wrong = { shape: { path: 'M0 0', viewBox: [0, 0, 0, 1] } }
    expect(() => completeOptions({ unit: wrong })).toThrow('options.unit.shape.viewBox')
    expect(() => completeOptions({ unit: { shape: 'cat' as 'heart' } })).toThrow('"heart"')
  })
})
