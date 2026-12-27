/**
 * What a pie leaves out or makes hard to read, told under it.
 */

import { limitOf } from '../../settings/words'
import type { ChartMessage } from '../../messages'
import type { Note } from '../notes'
import type { Setting } from '../setting'
import { notesOfDates } from '../whole'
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
export function notesOfPie(
  model: PieModel,
  rings: number,
  count: number,
  setting: Setting,
): Note[] {
  const { options, describe } = setting
  const { ends, extent, measure, notes } = model
  const { together, partial } = notesOfDates(ends, extent, setting)
  const { compute } = measure
  const { crowdedAbove } = options
  const warn = (code: string, values: ChartMessage['values']): Note => ({
    text: describe({ code, values }),
    warning: true,
  })
  return [
    ...together,
    ...notes.map(({ code, count: rows }) => warn(code, { count: rows })),
    ...partial,
    ...(compute !== undefined && !ADDITIVE.includes(compute)
      ? [warn('pie-not-additive', { compute })]
      : []),
    ...(rings > LEVELS ? [warn('pie-many-levels', { count: rings })] : []),
    ...(count > limitOf(crowdedAbove) ? [warn('crowded', { count })] : []),
  ]
}
