/**
 * What the dates of X tell under a drawing without an axis: an interval covered in part cannot be
 * drawn narrower there, as a bar is, and says it in words.
 */

import type { ChartTable, Value } from '../contracts/data'
import { partialEnds } from '../dates/coverage'
import type { Note } from './notes'
import type { Setting } from './setting'

/**
 * Tells the dates taken together, and the first and last intervals when the data covers them in part.
 *
 * @param ends First and last values of X.
 * @param extent First and last dates of the data, if X groups dates.
 * @param setting What is drawn, and texts.
 */
export function notesOfDates(
  [first, last]: readonly [Value | undefined, Value | undefined],
  extent: ChartTable['extent'] | null,
  { spec, format, describe }: Setting,
): { together: Note[]; partial: Note[] } {
  const { field = '', period, part } = spec.x ?? {}
  const label = (value: string) => format(value, field, 'label')
  const none = { together: [], partial: [] }
  if (!extent) return none
  if (part !== undefined) {
    const [from = '', to = ''] = [extent.from, extent.to].map((date) => label(date.slice(0, 10)))
    const text = describe({ code: 'dates-together', values: { from, to } })
    return { ...none, together: [{ text, warning: false }] }
  }
  if (period === undefined || typeof first !== 'string' || typeof last !== 'string') return none
  const partial = partialEnds([first, last], period, extent)
  const names = [partial.first < 1 ? first : '', partial.last < 1 && last !== first ? last : '']
  const shown = names.filter((name) => name !== '').map(label)
  if (shown.length === 0) return none
  const text = describe({ code: 'periods-partial', values: { names: shown.join(', ') } })
  return { ...none, partial: [{ text, warning: true }] }
}
