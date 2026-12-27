/**
 * Check of a chart without drawing it: every error at once, each with the setting at fault, for a
 * form, a test, or a model that writes a chart and corrects it. It needs no page.
 */

import type { ChartInput } from '../contracts/chart'
import type { ChartSpec } from '../contracts/spec'
import { isSource, sourceOf } from '../data/dataSource'
import { checkQuestion, questionOf, withBins } from '../data/question'
import { readSource } from '../data/source'
import { checkTable } from '../data/table'
import { PAGE } from '../draw/theme'
import { type ChartError, type ChartMessage, describeInEnglish } from '../messages'
import { figuresOf, isEmpty } from '../scene/figures'
import { layout } from '../scene/layout'
import { estimate } from '../scene/measure'
import type { Refuse } from '../settings/rules'
import { readOptions } from '../settings/schema'
import { completeSpec } from '../settings/spec'
import { asChartError, asIs } from './defaults'

/**
 * An error of a chart.
 */
export interface ChartProblem extends ChartMessage {
  /**
   * Setting at fault, `spec.y[0].field` for example, or `data`.
   */
  path: string

  /**
   * Its text: what is given, and what is expected.
   */
  text: string
}

/**
 * Size of the drawing tried, when the chart follows its container.
 */
const SIZE = { width: 640, height: 300 }

/**
 * Checks a chart without drawing it: its settings, then, once they are right, its figures. The
 * errors come all together at each of these two stages, and none means that the chart can be drawn.
 *
 * @param input The chart, as `createChart` takes it. Without `data`, the settings alone are checked.
 */
export async function checkChart(
  input: Pick<ChartInput, 'spec'> & Partial<ChartInput>,
): Promise<ChartProblem[]> {
  const { data, format = asIs, describe } = input
  const write = (message: ChartMessage) => describe?.(message) ?? describeInEnglish(message)
  const problems: ChartProblem[] = []
  const refuse: Refuse = ({ detail }, path) => {
    problems.push({ ...detail, path, text: write(detail) })
  }
  const spec = completeSpec(input.spec, refuse)
  const options = readOptions(input.options, refuse)
  if (problems.length > 0 || data === undefined) return problems
  try {
    const drawn = withBins(spec, options)
    const source = sourceOf(data)
    checkQuestion(drawn, source.capabilities, refuse)
    if (!isSource(data)) checkColumns(drawn, readSource(data).column, refuse)
    if (problems.length > 0) return problems
    const query = questionOf(drawn)
    const table = checkTable(await source.read(query, new AbortController().signal), query)
    const figures = figuresOf(table, drawn, asIs)
    if (!isEmpty(figures)) {
      const size = options.size === 'container' ? SIZE : options.size
      layout(figures, {
        spec: drawn,
        options,
        size,
        format,
        theme: PAGE,
        measure: estimate,
        describe: write,
      })
    }
  } catch (error) {
    const known = asChartError(error)
    const { path } = known.detail.values
    refuse(known, typeof path === 'string' ? path : 'data')
  }
  return problems
}

/**
 * Reads every column that a chart asks for.
 *
 * @param spec What to draw.
 * @param read Reads a column.
 * @param refuse Receives the error of each column that cannot be read.
 */
function checkColumns(
  { x, y, levels = [], series }: ChartSpec,
  read: (field: string) => unknown,
  refuse: Refuse,
): void {
  const asked: [string | undefined, string][] = [
    [x?.field, 'spec.x.field'],
    ...y.map(({ field }, index): [string, string] => [field, `spec.y[${index}].field`]),
    ...levels.map(({ field }, index): [string, string] => [field, `spec.levels[${index}].field`]),
    [series?.field, 'spec.series.field'],
  ]
  for (const [field, path] of asked) {
    try {
      if (field !== undefined) read(field)
    } catch (error) {
      const known = error as ChartError
      refuse(known, known.detail.code === 'column-unknown' ? path : 'data')
    }
  }
}
