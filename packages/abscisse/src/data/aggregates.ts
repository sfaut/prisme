/**
 * The computations of `dataProvider`, as SQL does them: a value missing counts for nothing, and a
 * group without a value has no sum, no average, no lowest nor highest, but a count of 0.
 */

/**
 * Names of the computations.
 */
export const COMPUTES = ['sum', 'avg', 'count', 'min', 'max'] as const

/**
 * A computation.
 */
export type Compute = (typeof COMPUTES)[number]

/**
 * Value of a period without a row: nothing was sold, hence 0, but there is no average of nothing.
 *
 * @param compute Computation.
 */
export function valueOfNothing(compute: Compute): number | null {
  return compute === 'sum' || compute === 'count' ? 0 : null
}

/**
 * Computes a figure per group.
 *
 * @param compute Computation.
 * @param codes Number of the group of each row, below 0 for a row left out.
 * @param count Number of groups.
 * @param valueAt Value of a row, `null` when it is missing.
 */
export function aggregate(
  compute: Compute,
  codes: readonly number[],
  count: number,
  valueAt: (row: number) => number | null,
): (number | null)[] {
  const totals = new Float64Array(count)
  const seen = new Uint32Array(count)
  codes.forEach((code, row) => {
    const value = code < 0 ? null : valueAt(row)
    if (value === null) return
    const total = totals[code] as number
    if (compute === 'min') totals[code] = seen[code] === 0 ? value : Math.min(total, value)
    else if (compute === 'max') totals[code] = seen[code] === 0 ? value : Math.max(total, value)
    else totals[code] = total + value
    seen[code] = (seen[code] as number) + 1
  })
  return Array.from(totals, (total, code) => {
    const values = seen[code] as number
    if (compute === 'count') return values
    if (values === 0) return null
    return compute === 'avg' ? total / values : total
  })
}
