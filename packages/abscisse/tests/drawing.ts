/**
 * Draws a chart without a browser, for the tests of a kind: texts at 6 pixels a character.
 */

import { asIs } from '../src/chart/defaults'
import type { Columns, Rows } from '../src/contracts/data'
import type { ChartOptions } from '../src/contracts/options'
import type { ChartSpec } from '../src/contracts/spec'
import { questionOf } from '../src/data/question'
import { PAGE } from '../src/draw/theme'
import { dataSource, describeInEnglish, completeOptions } from '../src/index'
import { figuresOf } from '../src/scene/figures'
import { layout } from '../src/scene/layout'
import type { Shape } from '../src/scene/shapes'
import { type Surface, surfaceOf } from '../src/scene/surface'
import { completeSpec } from '../src/settings/spec'

/**
 * Prepares and draws a chart.
 *
 * @param given What to draw.
 * @param rows Data.
 * @param options Settings.
 * @param size Size of the drawing.
 */
export async function draw(
  given: ChartSpec,
  rows: Rows | Columns,
  options: ChartOptions = {},
  size = { width: 600, height: 300 },
) {
  const spec = completeSpec(given)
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
  const all = (shapes: readonly Shape[]): Shape[] =>
    shapes.flatMap((shape) => [shape, ...all(shape.children ?? [])])
  const shapes = all(scene.shapes)
  return {
    scene,
    shapes,
    texts: shapes.flatMap(({ text }) => (text === undefined ? [] : [text])),
    paths: shapes.filter(({ name }) => name === 'path'),
    surface: surfaceOf(scene, setting) as Surface,
  }
}
