/**
 * What a pie leaves out or makes hard to read, told under it.
 */

import type { ChartMessage } from '../../messages'
import type { Note } from '../notes'
import type { Setting } from '../setting'
import { tellDates } from '../whole'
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
  const { options, describe } = setting
  const { ends, extent, measure, notes } = model
  const { together, partial } = tellDates(ends, extent, setting)
  const { compute } = measure
  const { legible } = options
  const warn = (code: string, values: ChartMessage['values']): Note => ({
    text: describe({ code, values }),
    warning: true,
  })
  return [
    ...together,
    ...notes.map(({ code, count: rows }) => warn(code, { count: rows })),
    ...partial,
    ...(compute !== undefined && !ADDITIVE.includes(compute)
      ? [warn('not-additive', { compute })]
      : []),
    ...(rings > LEVELS ? [warn('many-levels', { count: rings })] : []),
    ...(legible > 0 && count > legible ? [warn('crowded', { count })] : []),
  ]
}
