/**
 * Names of the periods of a chart, from the labels of the engine of the Pivoteur: Abscisse reads
 * neutral names (`2026-Q1`, `2026-W20`, `2026-01-15T10:30`), written to the unit of the slices,
 * where the engine writes `2026-T1`, `2026-S20` and every instant to the second.
 */

import type { Period } from 'abscisse'

import type { Cell } from '@/api/querySession/state'

/**
 * Units of the time of the day, from the longest, each with the length of the names it writes and
 * the end of a label that such a name leaves out.
 */
const TIMES = [
  { unit: 'hour', length: 13, rest: /^:00:00$/ },
  { unit: 'minute', length: 16, rest: /^:00$/ },
  { unit: 'second', length: 19, rest: /^$/ },
] as const

/**
 * Names of the periods of a column, all written to one unit: that of the step, or a finer one when
 * the slices start in the middle of it, an hour from 10:30.
 *
 * @param labels Labels of the engine, `null` for none.
 * @param unit Unit of the step.
 */
export function periodNames(labels: Cell[], unit: Period): Cell[] {
  const asked = TIMES.findIndex((time) => time.unit === unit)
  // An instant to the second at most: a label with a fraction already reads as its name.
  const instants = labels.filter((label) => label !== null && label.length === 19)
  const written = TIMES.findIndex(
    ({ length, rest }, index) =>
      index >= asked && instants.every((label) => rest.test(label!.slice(length))),
  )
  const length = TIMES[written]?.length ?? 19
  return labels.map((label) => {
    if (label === null || label.length < 7) {
      return label
    }
    return label[10] === ' '
      ? `${label.slice(0, 10)}T${label.length === 19 ? label.slice(11, length) : label.slice(11)}`
      : label.replace('-T', '-Q').replace('-S', '-W')
  })
}
