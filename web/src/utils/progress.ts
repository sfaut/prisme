/**
 * Completed shares of the progress bars, one computation for all of them: the
 * tabs of the results, the tab of the editor, the exports. A share goes from
 * 0 to 1; `null` stands for an unknown share (indeterminate bar). Several
 * estimates of the same work (the rows received, the share told by the
 * engine) give the most advanced one.
 */

/**
 * Share of `done` out of `total`, from 0 to 1; `null` when the total is
 * unknown or empty.
 *
 * @param done Work done (rows received, written).
 * @param total Work announced, `null` when unknown.
 * @returns The share, capped at 1, or `null`.
 */
export function shareOf(done: number, total: number | null): number | null {
  return total !== null && total > 0 ? Math.min(1, done / total) : null
}

/**
 * Most advanced of several estimates of the same work.
 *
 * @param shares Estimates, `null` when unknown.
 * @returns The greatest known share, `null` when none is known.
 */
export function mostAdvanced(...shares: (number | null)[]): number | null {
  const known = shares.filter((share) => share !== null)
  return known.length === 0 ? null : Math.max(...known)
}

/**
 * Share as a whole percent, rounded down: 100 % only once the work is done.
 *
 * @param share Share, from 0 to 1.
 * @returns The percent, from 0 to 100.
 */
export function percentOf(share: number): number {
  return Math.floor(share * 100)
}
