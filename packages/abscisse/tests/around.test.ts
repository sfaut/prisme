/**
 * What surrounds the figures: the texts never cover one another, the tooltip tells the figures of
 * the data, and what has no place is told.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import { placeAround } from '../src/chart/tooltip'
import type { Columns } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { shortOf } from '../src/dates/names'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { drawGuides } from '../src/scene/guides'
import { textColorOn } from '../src/scene/ink'
import { layout, type Setting } from '../src/scene/layout'
import { modelOf } from '../src/scene/model'
import { placesToRead, readAt, sentenceOf, tooltipAt } from '../src/scene/reading'
import type { Plot, Scene, Shape } from '../src/scene/shapes'
import { completeSpec } from '../src/settings/spec'

/**
 * Draws data, texts at 6 pixels a character.
 */
async function draw(
  data: Columns,
  spec: ChartSpec,
  options: ChartOptions = {},
  size = { width: 600, height: 300 },
): Promise<{ scene: Scene; plot: Plot; setting: Setting }> {
  const settled = completeSpec(spec)
  const table = await dataSource(data).read(questionOf(settled), new AbortController().signal)
  const setting: Setting = {
    spec: settled,
    options: completeOptions(options),
    size,
    theme: PAGE,
    measure: (text) => text.length * 6,
    format: (value, _field, place) =>
      place === 'tick'
        ? shortOf(String(value))
        : place === 'share'
          ? `${Math.round(Number(value) * 10) / 10}%`
          : String(value),
    describe: describeInEnglish,
  }
  const scene = layout(modelOf(table, settled, asIs), setting)
  return { scene, plot: scene.plot as Plot, setting }
}

const texts = ({ shapes }: Scene) =>
  shapes.flatMap(({ text }) => (text === undefined ? [] : [text]))

/**
 * Box of a text, at 6 pixels a character.
 */
function boxOf({ text = '', attributes }: Shape) {
  const width = text.length * 6
  const x = Number(attributes.x)
  const anchor = attributes['text-anchor']
  const left = anchor === 'middle' ? x - width / 2 : anchor === 'end' ? x - width : x
  return {
    text,
    left,
    right: left + width,
    top: Number(attributes.y) - 10,
    bottom: Number(attributes.y),
  }
}

/**
 * Texts that cover one another.
 */
function overlaps(shapes: readonly Shape[]): string[] {
  const boxes = shapes
    .filter(({ name, attributes }) => name === 'text' && !attributes.transform)
    .map(boxOf)
  return boxes.flatMap((a, index) =>
    boxes
      .slice(index + 1)
      .filter(
        (b) =>
          a.left < b.right - 0.1 &&
          b.left < a.right - 0.1 &&
          a.top < b.bottom - 0.1 &&
          b.top < a.bottom - 0.1,
      )
      .map((b) => `${a.text} | ${b.text}`),
  )
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun']
const DATA = {
  x: MONTHS.flatMap((month) => [month, month, month]),
  s: MONTHS.flatMap(() => ['France', 'Spain', 'Italy']),
  n: [10, 30, 60, 20, 20, 60, 40, 10, 50, 25, 25, 50, 0, 50, 50, 70, 20, 10],
}
const SPEC: ChartSpec = {
  kind: 'line',
  x: { field: 'x' },
  y: [{ field: 'n' }],
  series: { field: 's' },
}
const BARS: ChartSpec = { ...SPEC, kind: 'bar' }

describe('title and subtitle', () => {
  const title = { text: 'Sales' }
  const subtitle = { text: 'By month' }
  const headings = ({ shapes }: Scene) => shapes.filter(({ attributes }) => attributes['font-size'])

  it('stand above the legend and the figures, whatever the place of the legend', async () => {
    for (const place of ['top', 'right', 'bottom', 'none'] as const) {
      const { scene, plot } = await draw(DATA, SPEC, { title, subtitle, legend: { place } })
      const [first, second] = headings(scene).map(({ attributes }) => Number(attributes.y))
      expect(first).toBeLessThan(second as number)
      const others = scene.shapes.filter((shape) => !headings(scene).includes(shape))
      const tops = others.filter(({ name }) => name === 'text').map((shape) => boxOf(shape).top)
      expect(Math.min(plot.frame.top, ...tops)).toBeGreaterThan(second as number)
    }
  })

  it('take no room without a text', async () => {
    const without = await draw(DATA, SPEC)
    const empty = await draw(DATA, SPEC, { title: { text: '', fontSize: 40 } })
    expect(empty.plot.frame).toEqual(without.plot.frame)
  })

  it('have each their side, size, weight and color', async () => {
    const { scene } = await draw(DATA, SPEC, {
      title: { ...title, align: 'right', fontSize: 20, bold: false, color: '#ff0000' },
      subtitle: { ...subtitle, align: 'center', bold: true },
    })
    const [first, second] = headings(scene).map(({ attributes }) => attributes)
    expect(first).toMatchObject({ x: 600, 'text-anchor': 'end', 'font-size': 20, fill: '#ff0000' })
    expect(first).not.toHaveProperty('font-weight')
    expect(second).toMatchObject({ x: 300, 'text-anchor': 'middle', 'font-weight': 600 })
  })

  it('go on the next lines, and leave most of a small drawing to the figures', async () => {
    const long = { text: 'Sales of every shop of the country, by month and by product '.repeat(3) }
    const large = await draw(DATA, SPEC, { title: long })
    expect(headings(large.scene).length).toBeGreaterThan(1)
    const small = await draw(
      DATA,
      SPEC,
      { title: long, subtitle: long },
      { width: 200, height: 120 },
    )
    expect(small.plot.frame.top).toBeLessThan(80)
    expect(headings(small.scene).at(-1)?.text).toMatch(/…$/)
  })

  it('are said first to a screen reader', async () => {
    const { scene } = await draw(DATA, SPEC, { title, subtitle })
    expect(scene.label).toMatch(/^Sales\. By month\. Lines of France/)
  })
})

describe('legend', () => {
  it('names the series beside their colors, out of the figures', async () => {
    for (const place of ['top', 'bottom', 'right'] as const) {
      const { scene, plot } = await draw(DATA, SPEC, { legend: { place } })
      expect(texts(scene)).toEqual(expect.arrayContaining(['France', 'Spain', 'Italy']))
      const squares = scene.shapes.filter(({ name }) => name === 'rect')
      expect(squares.map(({ attributes }) => attributes.fill)).toEqual([
        '#217bf4',
        '#059a46',
        '#ca40a1',
      ])
      for (const { attributes } of squares) {
        const [x, y] = [Number(attributes.x), Number(attributes.y)]
        const { left, right, top, bottom } = plot.frame
        expect(x > right || x + 10 < left || y + 10 < top || y > bottom).toBe(true)
      }
      expect(overlaps(scene.shapes)).toEqual([])
    }
  })

  it('is left out for a single series, unless asked, and when it is not wanted', async () => {
    const one = { x: ['a', 'b'], n: [1, 2] }
    const spec: ChartSpec = { kind: 'line', x: { field: 'x' }, y: [{ field: 'n' }] }
    expect(texts((await draw(one, spec)).scene)).not.toContain('n')
    expect(texts((await draw(one, spec, { legend: { singleSeries: true } })).scene)).toContain('n')
    expect(texts((await draw(DATA, SPEC, { legend: { place: 'none' } })).scene)).not.toContain(
      'France',
    )
  })

  it.each(['top', 'bottom', 'right'] as const)(
    'counts the names that it cannot hold, at the %s',
    async (place) => {
      const s = Array.from({ length: 80 }, (_, index) => `Series ${index}`)
      const { scene, plot } = await draw({ x: s.map(() => 'a'), s, n: s.map((_, i) => i) }, SPEC, {
        legend: { place },
      })
      const named = texts(scene).filter((text) => text.startsWith('Series')).length
      expect(texts(scene)).toContain(`+${80 - named}`)
      expect(plot.frame.bottom - plot.frame.top).toBeGreaterThan(120)
      expect(overlaps(scene.shapes)).toEqual([])
    },
  )
})

describe('fixed lines', () => {
  const dates = { x: ['2026-01', '2026-02', '2026-03'], n: [10, 20, 30] }
  const line: ChartSpec = { kind: 'line', x: { field: 'x', type: 'date' }, y: [{ field: 'n' }] }
  const upright = ({ shapes }: Scene) =>
    shapes
      .filter(({ attributes }) => attributes['stroke-dasharray'] === '6 4')
      .map(({ attributes }) => attributes)

  it('stand at their value, for which the axis makes room', async () => {
    const { scene, plot } = await draw(DATA, SPEC, {
      references: [{ axis: 'y', at: 95, label: 'Target' }],
    })
    const [target] = upright(scene)
    expect(target?.y1).toBe(target?.y2)
    expect(plot.valueAt(Number(target?.y1))).toBeCloseTo(95)
    expect(Number(target?.y1)).toBeGreaterThanOrEqual(plot.frame.top)
    expect(texts(scene)).toContain('Target')
  })

  it('stand at their date, between two months too', async () => {
    const at = async (date: string, kind: 'line' | 'bar') => {
      const { scene, plot } = await draw(
        dates,
        { ...line, kind },
        { references: [{ axis: 'x', at: date }] },
      )
      const [january = 0, february = 0] = plot.positions
      return (Number(upright(scene)[0]?.x1) - january) / (february - january)
    }
    expect(await at('2026-02', 'line')).toBeCloseTo(1)
    expect(await at('2026-01-16', 'line')).toBeCloseTo(0.5, 1)
    // The bar of January goes from its first day to its last one.
    expect(await at('2026-01', 'bar')).toBeCloseTo(0)
    expect(await at('2026-01-01', 'bar')).toBeCloseTo(-0.5)
    expect(await at('2026-01-16', 'bar')).toBeCloseTo(0, 1)
  })

  it('go along the other way on horizontal bars', async () => {
    const references = [
      { axis: 'y' as const, at: 40, label: 'Target' },
      { axis: 'x' as const, at: 'Mar' },
    ]
    const { scene, plot } = await draw(DATA, { ...BARS, direction: 'horizontal' }, { references })
    const [value, name] = upright(scene)
    expect(value?.x1).toBe(value?.x2)
    expect(name?.y1).toBeCloseTo(plot.positions[2] as number)
  })

  it('are told when they have no place', async () => {
    const references = [
      { axis: 'y' as const, at: 500, label: 'Dream' },
      { axis: 'x' as const, at: 'Dec' },
    ]
    const { scene } = await draw(DATA, SPEC, { references, axes: { y: { max: 100 } } })
    expect(texts(scene)).toContain('Fixed line beyond the axes: Dream, Dec')
    expect(upright(scene)).toEqual([])
  })

  it('refuse what is not a value of their axis', async () => {
    await expect(draw(DATA, SPEC, { references: [{ axis: 'y', at: 'Mar' }] })).rejects.toThrow(
      'options.references[0].at',
    )
    await expect(draw(dates, line, { references: [{ axis: 'x', at: 'soon' }] })).rejects.toThrow(
      'a date',
    )
  })

  it('part their names', async () => {
    const references = [50, 51, 52, 53].map((at) => ({
      axis: 'y' as const,
      at,
      label: `Line ${at}`,
    }))
    const { scene } = await draw(DATA, SPEC, { references })
    expect(overlaps(scene.shapes.filter(({ text }) => text?.startsWith('Line')))).toEqual([])
  })
})

describe('values of the marks', () => {
  it.each<[string, ChartSpec]>([
    ['lines', SPEC],
    ['bars', BARS],
    ['stacked bars', { ...BARS, stack: 'value' }],
    ['horizontal bars', { ...BARS, direction: 'horizontal' }],
    ['horizontal stacked bars', { ...BARS, direction: 'horizontal', stack: 'share' }],
  ])('never cover one another nor leave the drawing: %s', async (_, spec) => {
    for (const width of [600, 260]) {
      const { scene } = await draw(
        DATA,
        spec,
        { valueLabels: { show: 'all' } },
        { width, height: 300 },
      )
      expect(overlaps(scene.shapes)).toEqual([])
      for (const shape of scene.shapes.filter(({ name }) => name === 'text')) {
        const { left, right, top } = boxOf(shape)
        expect(left).toBeGreaterThanOrEqual(-0.1)
        expect(right).toBeLessThanOrEqual(width + 0.1)
        expect(top).toBeGreaterThanOrEqual(-2)
      }
    }
  })

  it('are all kept when asked', async () => {
    const count = async (overlap: 'hide' | 'keep') => {
      // Wide figures, so that each one reaches over its neighbours.
      const data = { ...DATA, n: DATA.n.map((figure) => figure * 100_000_000) }
      const options = { valueLabels: { show: 'all' as const, overlap } }
      const { scene } = await draw(data, SPEC, options, { width: 260, height: 300 })
      return scene.shapes.filter(({ attributes }) => attributes['paint-order'] === 'stroke').length
    }
    expect(await count('keep')).toBe(18)
    expect(await count('hide')).toBeLessThan(18)
  })

  it('are the last, or the lowest under its point and the highest over it', async () => {
    const one = { x: ['a', 'b', 'c', 'd'], n: [5, 91, 3, 47] }
    const spec: ChartSpec = { kind: 'line', x: { field: 'x' }, y: [{ field: 'n' }] }
    const written = async (show: 'last' | 'extremes') => {
      const { scene } = await draw(one, spec, { valueLabels: { show } })
      return scene.shapes
        .filter(({ attributes }) => attributes['paint-order'] === 'stroke')
        .map((shape) => ({ text: shape.text, y: Number(shape.attributes.y), spots: scene.spots }))
    }
    expect((await written('last')).map(({ text }) => text)).toEqual(['47'])
    const [highest, lowest] = await written('extremes')
    expect([highest?.text, lowest?.text]).toEqual(['91', '3'])
    expect(highest?.y).toBeLessThan(highest?.spots[1]?.y as number)
    expect(lowest?.y).toBeGreaterThan(lowest?.spots[2]?.y as number)
  })

  it.each([
    ['#000000', '#ffffff'],
    ['#fff', '#18181b'],
    ['#217bf4', '#ffffff'],
    ['#b8b87f', '#18181b'],
    ['var(--accent)', null],
  ])('are read over %s', (color, ink) => {
    expect(textColorOn(color)).toBe(ink)
  })
})

describe('reading', () => {
  it('finds the place nearest to the pointer, and the series pointed', async () => {
    const { scene, plot } = await draw(DATA, SPEC)
    const x = plot.positions[3] as number
    const y = plot.heightOf(2, 3) as number
    expect(readAt(scene, x + 9, y + 2, 'x')).toEqual({ place: 3, series: 2 })
    expect(readAt(scene, x, plot.frame.bottom + 60, 'x')).toBeNull()
    expect(readAt(scene, x + 40, plot.frame.top, 'mark')).toBeNull()
    expect(readAt(scene, x + 3, y, 'mark')).toEqual({ place: 3, series: 2 })
  })

  it('finds the area or the bar under the pointer', async () => {
    const stacked = await draw(DATA, { ...SPEC, stack: 'value' })
    const under = (stacked.plot.heightOf(1, 2) as number) + 2
    expect(readAt(stacked.scene, stacked.plot.positions[2] as number, under, 'x')?.series).toBe(1)
    const horizontal = await draw(DATA, { ...BARS, direction: 'horizontal' })
    const box = horizontal.scene.spots.find(({ place, series }) => place === 4 && series === 1)?.box
    expect(readAt(horizontal.scene, (box?.left ?? 0) + 5, (box?.top ?? 0) + 1, 'x')).toEqual({
      place: 4,
      series: 1,
    })
  })

  it('tells the figures of the data, their total and their shares', async () => {
    const { plot, setting } = await draw(DATA, SPEC, { tooltip: { total: true, shares: true } })
    const told = tooltipAt(plot, { place: 0, series: 1 }, setting)
    expect(told.title).toBe('Jan')
    expect(
      told.rows.map(({ name, value, share, pointed }) => [name, value, share, pointed]),
    ).toEqual([
      ['France', '10', '10%', false],
      ['Spain', '30', '30%', true],
      ['Italy', '60', '60%', false],
    ])
    expect(told.total).toEqual({ name: 'Total', value: '100', share: '100%' })
    expect(sentenceOf(told)).toBe('Jan: France 10, Spain 30, Italy 60')
  })

  it('puts the greatest first, or tells the one pointed alone', async () => {
    const names = async (tooltip: ChartOptions['tooltip'], spec = SPEC) => {
      const { plot, setting } = await draw(DATA, spec, { tooltip: tooltip ?? {} })
      return tooltipAt(plot, { place: 0, series: 0 }, setting).rows.map(({ name }) => name)
    }
    expect(await names({ sort: 'value' })).toEqual(['Italy', 'Spain', 'France'])
    expect(await names({ values: 'pointed' })).toEqual(['France'])
    expect(await names({}, { ...BARS, stack: 'value' })).toEqual(['Italy', 'Spain', 'France'])
  })

  it('has no share of a total with negative figures, nor a figure where there is none', async () => {
    const data = { x: ['a', 'a', 'b'], s: ['p', 'q', 'p'], n: [10, -5, 3] }
    const { plot, setting } = await draw(data, SPEC, { tooltip: { shares: true } })
    expect(
      tooltipAt(plot, { place: 0, series: -1 }, setting).rows.map(({ share }) => share),
    ).toEqual(['', ''])
    expect(
      tooltipAt(plot, { place: 1, series: -1 }, setting).rows.map(({ value }) => value),
    ).toEqual(['3', '–'])
  })

  it('counts the series beyond 24, the one pointed always told', async () => {
    const s = Array.from({ length: 40 }, (_, index) => `s${index}`)
    const { plot, setting } = await draw({ x: s.map(() => 'a'), s, n: s.map(() => 1) }, SPEC)
    const told = tooltipAt(plot, { place: 0, series: 39 }, setting)
    expect([told.rows.length, told.more, told.rows.at(-1)?.name]).toEqual([24, 16, 's39'])
  })

  it('reads a peak among a million points', async () => {
    const x = Array.from({ length: 200_000 }, (_, index) => index)
    const n = x.map((index) => (index === 123_457 ? 1000 : index % 50))
    const { scene, plot } = await draw(
      { x, n },
      { kind: 'line', x: { field: 'x' }, y: [{ field: 'n' }] },
    )
    expect(readAt(scene, plot.positions[123_457] as number, plot.frame.top + 1, 'x')?.place).toBe(
      123_457,
    )
    expect(placesToRead(scene).length).toBeLessThan(3000)
  })
})

describe('guides', () => {
  const names = (shapes: readonly Shape[]) => shapes.map(({ name }) => name)

  it('are a line and points on lines, a band under bars', async () => {
    const lines = await draw(DATA, SPEC)
    const onLines = drawGuides(lines.plot, { place: 1, series: 0 }, 50, lines.setting)
    expect([names(onLines.under), names(onLines.over)]).toEqual([
      [],
      ['line', 'circle', 'circle', 'circle'],
    ])
    const bars = await draw(DATA, BARS)
    const onBars = drawGuides(bars.plot, { place: 1, series: 0 }, 50, bars.setting)
    expect([names(onBars.under), names(onBars.over)]).toEqual([['rect'], []])
  })

  it('write their values on the axes, whichever way the bars go', async () => {
    for (const direction of ['vertical', 'horizontal'] as const) {
      const guides = {
        x: { line: 'dashed' as const, label: true },
        y: { line: 'solid' as const, label: true },
      }
      const { plot, setting, scene } = await draw(DATA, { ...BARS, direction }, { guides })
      const at = direction === 'vertical' ? plot.frame.top : plot.frame.right
      const { over } = drawGuides(plot, { place: 1, series: 0 }, at, setting)
      expect(over.flatMap(({ text }) => text ?? [])).toEqual([
        'Feb',
        String(Math.round(plot.valueAt(at))),
      ])
      expect(names(over).filter((name) => name === 'line')).toHaveLength(2)
      expect(scene.shapes).not.toHaveLength(0)
    }
  })
})

describe('tooltip', () => {
  const VIEW = { width: 1000, height: 600 }
  const at = (x: number, y: number) => ({ left: x, right: x, top: y, bottom: y })

  it.each([
    ['at the right', 100, 300, { left: 114, top: 250 }],
    ['at the left, near the right edge', 950, 300, { left: 736, top: 250 }],
    ['below the top edge', 100, 10, { left: 114, top: 8 }],
    ['above the bottom edge', 100, 595, { left: 114, top: 492 }],
  ])('stands %s', (_, x, y, place) => {
    expect(placeAround(at(x, y), { width: 200, height: 100 }, false, VIEW)).toEqual(place)
  })

  it('stands beside a mark, or over it, without covering it', () => {
    const [bar, size] = [
      { left: 100, right: 140, top: 200, bottom: 400 },
      { width: 200, height: 100 },
    ]
    expect(placeAround(bar, size, false, VIEW)).toEqual({ left: 154, top: 250 })
    expect(placeAround(bar, size, true, VIEW)).toEqual({ left: 20, top: 86 })
    expect(placeAround({ ...bar, top: 50 }, size, true, VIEW)).toEqual({ left: 20, top: 428 })
  })

  it('stands over or under the pointer in a narrow window, never on it', () => {
    expect(
      placeAround(at(160, 300), { width: 280, height: 100 }, false, { width: 320, height: 600 }),
    ).toEqual({
      left: 20,
      top: 186,
    })
    expect(
      placeAround(at(160, 50), { width: 280, height: 100 }, false, { width: 320, height: 600 }),
    ).toEqual({
      left: 20,
      top: 78,
    })
  })
})
