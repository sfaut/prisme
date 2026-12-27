/**
 * What a pie leaves out or makes hard to read, told under it.
 */

import { partialEnds } from '../../dates/coverage'
import type { ChartMessage } from '../../messages'
import type { Note } from '../notes'
import type { Setting } from '../setting'
import type { PieModel } from './tree'

/**
 * Levels beyond which a pie is hard to read (decision 13).
 */
const LEVELS = 3

/**
 * Computations whose figures add up: a sum of averages is no figure of the data.
 */
const ADDITIVE = ['sum', 'count']

/**
 * Gathers what is told under a pie.
 *
 * @param model Figures.
 * @param rings Rings drawn.
 * @param count Slices of the outer ring.
 * @param setting Settings and texts.
 */
export function tellPie(model: PieModel, rings: number, count: number, setting: Setting): Note[] {
  const { spec, options, format, describe } = setting
  const { field = '', step, part } = spec.x ?? {}
  const { ends, extent, measure } = model
  const label = (value: string) => format(value, field, 'label')
  const notes: { message: ChartMessage; warning: boolean }[] = []
  const warn = (code: string, values: ChartMessage['values']) =>
    notes.push({ message: { code, values }, warning: true })

  if (part !== undefined && extent) {
    const [from = '', to = ''] = [extent.from, extent.to].map((date) => label(date.slice(0, 10)))
    notes.push({ message: { code: 'dates-together', values: { from, to } }, warning: false })
  }
  for (const { code, count: rows } of model.notes) warn(code, { count: rows })
  const [first, last] = ends
  if (step !== undefined && extent && typeof first === 'string' && typeof last === 'string') {
    // A slice cannot show that it is incomplete, as a bar does: it is told in words.
    const partial = partialEnds([first, last], step, extent)
    const names = [partial.first < 1 ? first : '', partial.last < 1 && last !== first ? last : '']
    const shown = names.filter((name) => name !== '').map(label)
    if (shown.length > 0) warn('slices-partial', { names: shown.join(', ') })
  }
  const { compute } = measure
  if (compute !== undefined && !ADDITIVE.includes(compute)) warn('not-additive', { compute })
  if (rings > LEVELS) warn('many-levels', { count: rings })
  if (options.legible > 0 && count > options.legible) warn('crowded', { count })
  return notes.map(({ message, warning }) => ({ text: describe(message), warning }))
}
