/**
 * The Sankey, from the data to the shapes: flows as thick as their figures, a way that keeps its
 * thickness, and a loop refused.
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
import { distanceTo, traceElbow } from '../src/scene/sankey/elbow'
import { pickedAt } from '../src/scene/sankey/surface'
import { layout } from '../src/scene/layout'
import { type Surface, surfaceOf } from '../src/scene/surface'
import { completeSpec } from '../src/settings/spec'

const SPEC: ChartSpec = {
  kind: 'sankey',
  x: { field: 'from' },
  y: [{ field: 'n' }],
  series: { field: 'to' },
}

/**
 * Rows of flows, written `A>B 10`.
 */
const rowsOf = (...flows: string[]): Rows =>
  flows.map((flow) => {
    const [, from = '', to = '', n] = /^(.*)>(.*) (.*)$/.exec(flow) ?? []
    return { from: from === '' ? null : from, to: to === '' ? null : to, n: Number(n) }
  })

const ORDERS = rowsOf('Web>France 60', 'Web>Spain 20', 'Shop>France 40', 'France>Sent 90')

/**
 * Draws a Sankey, texts at 6 pixels a character.
 */
async function draw(rows: Rows, options: ChartOptions = {}, size = { width: 600, height: 300 }) {
  const spec = completeSpec(SPEC)
  const table = await dataSource(rows).read(questionOf(spec), new AbortController().signal)
  const setting = {
    spec,
    options: completeOptions(options),
    size,
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: (value: number | string, _field: string, place: string) =>
      place === 'share' ? `${Math.round(Number(value))}%` : String(value),
    describe: describeInEnglish,
  }
  const scene = layout(figuresOf(table, spec, asIs), setting)
  const { sankey } = scene
  if (sankey === undefined) throw new Error('no flows')
  return { scene, sankey, surface: surfaceOf(scene, setting) as Surface }
}

const texts = ({ shapes }: { shapes: readonly { text?: string }[] }) =>
  shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))

describe('sankey', () => {
  it('are as thick as their figures', async () => {
    const { sankey } = await draw(ORDERS)
    const [first, second, third] = sankey.flows.map(({ width }) => width)
    expect((first ?? 0) / (second ?? 1)).toBeCloseTo(3)
    expect((first ?? 0) / (third ?? 1)).toBeCloseTo(1.5)
  })

  it('leave the left of the drawing and end at its right', async () => {
    const { sankey } = await draw(ORDERS)
    expect(Math.min(...sankey.nodes.map(({ left }) => left))).toBe(0)
    expect(Math.max(...sankey.nodes.map(({ right }) => right))).toBe(600)
  })

  it('stand apart by the gap asked, inside their node, without a change of thickness', async () => {
    const [none, apart] = [await draw(ORDERS), await draw(ORDERS, { sankey: { gap: 8 } })]
    const web = apart.sankey.nodes[0]
    const [high, low] = [apart.sankey.flows[0], apart.sankey.flows[1]]
    const [a, b] = [high?.points[0]?.y ?? 0, low?.points[0]?.y ?? 0].toSorted((x, y) => x - y)
    const both = ((high?.width ?? 0) + (low?.width ?? 0)) / 2
    expect((b ?? 0) - (a ?? 0) - both).toBeCloseTo(8)
    expect((web?.bottom ?? 0) - (web?.top ?? 0)).toBeCloseTo(both * 2 + 8)
    const ratio = (one: typeof none) =>
      (one.sankey.flows[0]?.width ?? 0) / (one.sankey.flows[1]?.width ?? 1)
    expect(ratio(apart)).toBeCloseTo(ratio(none))
  })

  it('keep half of the height however many nodes there are', async () => {
    const many = rowsOf(...Array.from({ length: 80 }, (_, index) => `N${index}>All 1`))
    const { sankey, scene } = await draw(many, { sankey: { gap: 10 } })
    const thick = sankey.flows.reduce((sum, { width }) => sum + width, 0)
    expect(thick).toBeGreaterThan(130)
    for (const { top, bottom } of sankey.nodes) {
      expect(top).toBeGreaterThanOrEqual(-0.01)
      expect(bottom).toBeLessThanOrEqual(300)
    }
    expect(texts(scene)).toContain('Hard to read: 81 categories')
  })

  it('draw the widest first, each with an edge of the background', async () => {
    const { scene } = await draw(ORDERS)
    const lines = scene.shapes.filter(({ name }) => name === 'path')
    expect(lines).toHaveLength(8)
    const widths = lines.map(({ attributes }) => Number(attributes['stroke-width']))
    expect(widths[0]).toBeCloseTo((widths[1] ?? 0) + 2)
    expect(widths[1]).toBeGreaterThan(widths[7] ?? 0)
    const bare = await draw(ORDERS, { sankey: { border: 0 } })
    expect(bare.scene.shapes.filter(({ name }) => name === 'path')).toHaveLength(4)
  })

  it.each([
    [rowsOf('A>B 1', 'B>C 1', 'C>A 1'), 'A → B → C → A'],
    [rowsOf('X>A 1', 'A>A 2'), 'A → A'],
  ])('refuse a loop, which they name', async (rows, names) => {
    await expect(draw(rows)).rejects.toThrow(`which has no beginning: ${names}`)
  })

  it('refuse a negative figure and a flow given twice', async () => {
    await expect(draw(rowsOf('A>B -1'))).rejects.toThrow('"A → B" has a negative value')
    await expect(draw(rowsOf('A>B 1', 'A>B 2'))).rejects.toThrow('2 values for "A → B"')
  })

  it('count what has no source or no target', async () => {
    const { scene } = await draw(rowsOf('A>B 1', '>B 2', 'A> 3', '> 0'))
    expect(texts(scene)).toContain('Flows left out for want of a source or of a target: 2')
  })

  it('are refused beyond what a page can place', async () => {
    const many = Array.from({ length: 5001 }, (_, index) => `N${index}>All 1`)
    await expect(draw(rowsOf(...many))).rejects.toThrow('5001 flows: a Sankey draws 5000 at most')
  })

  it('go through long chains', async () => {
    const chain = Array.from({ length: 3000 }, (_, step) => `${step}>${step + 1} 1`)
    await expect(draw(rowsOf(...chain, '3000>0 1'))).rejects.toThrow('the flows go in a loop')
  })
})

describe('way of a flow', () => {
  it('goes straight, turns in the middle, and goes straight again', () => {
    const { points } = traceElbow({ x: 0, y: 0 }, { x: 100, y: 40 }, 4, 0.5)
    expect(points[1]).toEqual({ x: 25, y: 0 })
    expect(points.at(-2)?.x).toBeCloseTo(75)
    expect(points.at(-2)?.y).toBeCloseTo(40)
  })

  it('widens a turn too tight for its thickness', () => {
    const { points } = traceElbow({ x: 0, y: 0 }, { x: 100, y: 40 }, 30, 0.1)
    expect(points[1]?.x).toBeLessThan(40)
  })

  it('is found by its distance', () => {
    const points = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
    ]
    expect(distanceTo(points, { x: 5, y: 3 })).toBe(3)
    expect(distanceTo(points, { x: 13, y: 4 })).toBe(5)
  })
})

describe('reading', () => {
  it('finds a flow, a node, and nothing beside them', async () => {
    const { sankey, surface } = await draw(ORDERS)
    const middle = sankey.flows[0]?.points[11] ?? { x: 0, y: 0 }
    const flow = surface.find(middle.x, middle.y)
    expect(flow).not.toBeNull()
    const told = surface.content({ place: 4 + 1, series: -1 })
    expect(told.title).toBe('Web → France')
    expect(told.rows.map(({ name, value }) => [name, value])).toEqual([
      ['n', '60'],
      ['Share of Web', '75%'],
      ['Share of France', '60%'],
    ])
    expect(surface.find(5, 299.9)?.place ?? null).not.toBe(4)
  })

  it('tells what a node receives and sends when they differ', async () => {
    const { surface } = await draw(ORDERS)
    const told = surface.content({ place: 2, series: -1 })
    expect(told.title).toBe('France')
    expect(told.rows.map(({ name, value }) => [name, value])).toEqual([
      ['Received', '100'],
      ['Sent', '90'],
    ])
  })

  it('follows the flows with the keyboard', async () => {
    const { sankey, surface } = await draw(ORDERS)
    const step = (key: string, place: number) =>
      surface.move(key, { place, series: -1 })?.place ?? -1
    const flow = step('ArrowRight', 0)
    expect(pickedAt(sankey, flow)).toEqual({ x: 'Web', series: 'France' })
    const node = step('ArrowRight', flow)
    expect(pickedAt(sankey, node)).toEqual({ x: 'France' })
    expect(step('ArrowLeft', node)).toBe(flow)
    expect(surface.places).toHaveLength(9)
  })
})
