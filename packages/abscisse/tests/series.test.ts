/**
 * What takes a color of its own: told once drawn, and colored by its name where the settings say so.
 */

import { asIs } from '../src/chart/defaults'
import { describe, expect, it } from 'vitest'

import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, DEFAULT_COLORS, completeOptions } from '../src/index'
import { figuresOf } from '../src/scene/figures'
import { layout } from '../src/scene/layout'
import { completeSpec } from '../src/settings/spec'

const ROWS = [
  { month: '2026-01', country: 'France', n: 5 },
  { month: '2026-01', country: 'constructor', n: 3 },
  { month: '2026-02', country: 'France', n: 6 },
  { month: '2026-02', country: 'constructor', n: 4 },
]

const [first = '', second = ''] = DEFAULT_COLORS

/**
 * What a chart tells of its colors, and every color it writes.
 */
async function draw(given: ChartSpec, options: ChartOptions = {}) {
  const spec = completeSpec(given)
  const table = await dataSource(ROWS).read(questionOf(spec), new AbortController().signal)
  const scene = layout(figuresOf(table, spec, asIs), {
    spec,
    options: completeOptions(options),
    size: { width: 600, height: 300 },
    theme: PAGE,
    measure: (text: string) => text.length * 6,
    format: String,
    describe: describeInEnglish,
  })
  return { series: scene.series, written: JSON.stringify(scene.shapes) }
}

const y = [{ field: 'n', compute: 'sum' as const }]
const month = { field: 'month' }
const country = { field: 'country' }

describe.each<[string, ChartSpec, string, string]>([
  ['lines', { kind: 'line', x: month, y, series: country }, 'France', 'constructor'],
  ['bars', { kind: 'bar', x: month, y, series: country }, 'France', 'constructor'],
  ['a ranking', { kind: 'ranking', x: month, y, series: country }, 'France', 'constructor'],
  ['a podium', { kind: 'ranking', y, series: country }, 'France', 'constructor'],
  ['a pie', { kind: 'pie', x: country, y }, 'France', 'constructor'],
])('%s', (_, spec, one, other) => {
  it('tells its series and their colors', async () => {
    expect((await draw(spec)).series).toEqual([
      { name: one, label: one, color: first },
      { name: other, label: other, color: second },
    ])
  })

  it('gives a name the color chosen, the others keeping theirs', async () => {
    const { series, written } = await draw(spec, {
      colorsByName: { constructor: '#123456', Spain: '#654321' },
    })
    expect(series.map(({ color }) => color)).toEqual([first, '#123456'])
    expect(written).toContain('#123456')
    expect(written).not.toContain(second)
  })
})

it('tells and colors the nodes of the flows', async () => {
  const { series, written } = await draw(
    { kind: 'sankey', x: country, y, series: month },
    { colorsByName: { '2026-01': '#123456' } },
  )
  expect(series.map(({ name }) => name)).toEqual(['France', 'constructor', '2026-01', '2026-02'])
  expect(written).toContain('#123456')
})
