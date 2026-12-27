/**
 * What a chart does without being told: the text of its values, and that of an error of a source.
 */

import type { ValueFormat } from '../contracts/chart'
import { shortOf } from '../dates/names'
import { ChartError } from '../messages'

/**
 * Days of the week, from Monday.
 */
const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

/**
 * Writes a value as it is, a date without what the row under it says, a share with its sign, a day
 * of the week by its name.
 *
 * @param value Value.
 * @param _field Its column.
 * @param place Where it is written.
 * @param part Part of a date that it stands for, if any.
 */
export const asIs: ValueFormat = (value, _field, place, part) => {
  if (place === 'share' && typeof value === 'number') return `${Math.round(value * 10) / 10}%`
  if (part === 'day-of-week') return WEEKDAYS[Number(value) - 1] ?? String(value)
  return place === 'tick' ? shortOf(String(value)) : String(value)
}

/**
 * The error of a chart: its own, or the reason a source gives.
 *
 * @param error What was thrown.
 */
export function asChartError(error: unknown): ChartError {
  if (error instanceof ChartError) return error
  const reason = error instanceof Error ? error.message : String(error)
  return new ChartError('read-failed', { reason })
}
