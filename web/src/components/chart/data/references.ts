/**
 * Fixed lines of a chart, as they are typed, and as they are drawn.
 */

import type { Reference } from 'abscisse'

import type { ChartReference } from '@/api/generated/ChartReference'

import { readNumber } from '../numbers'

/**
 * A date typed whole: a year, a quarter, a month, a week or a day, with a time or not.
 */
const DATE = /^\d{4}(-(\d{2}|[QHW]\d+)(-\d{2}([ T]\d{2}(:\d{2}){0,2})?)?)?$/

/**
 * Lines that can be drawn: one whose value is not typed yet is left out.
 *
 * @param references Lines of the chart.
 * @param x What X holds: its lines stand at a number, at a date or at a name.
 */
export function drawnReferences(
  references: readonly ChartReference[],
  x: 'number' | 'date' | 'text',
): Reference[] {
  return references.flatMap(({ axis, at, label, color }): Reference[] => {
    const text = at.trim()
    const place =
      axis === 'y' || x === 'number'
        ? readNumber(text)
        : text !== '' && (x === 'text' || DATE.test(text))
          ? text
          : null
    if (place === null) {
      return []
    }
    return [
      { axis, at: place, ...(label === '' ? {} : { label }), ...(color === '' ? {} : { color }) },
    ]
  })
}
