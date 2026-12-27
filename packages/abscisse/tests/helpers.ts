/**
 * What several tests share: the sales of the study (`docs/ideas/CHART-LIBRARY.md`, case 3), and
 * the wait for a chart.
 */

import type { Rows } from '../src/contracts/data'

/**
 * Freezes a value at every level: a write into it throws.
 *
 * @param value Value to freeze.
 */
export function freeze<T>(value: T): T {
  if (typeof value === 'object' && value !== null) {
    Object.values(value).forEach(freeze)
    Object.freeze(value)
  }
  return value
}

const SALES: [string, string, string, number][] = [
  ['2026-01-04', 'France', 'Livres', 40],
  ['2026-01-04', 'France', 'Jeux', 25],
  ['2026-01-19', 'France', 'Livres', 60],
  ['2026-01-27', 'France', 'Jeux', 35],
  ['2026-01-04', 'Belgique', 'Livres', 30],
  ['2026-01-22', 'Belgique', 'Livres', 55],
  ['2026-01-22', 'Belgique', 'Jeux', 20],
  ['2026-02-03', 'France', 'Livres', 30],
  ['2026-02-03', 'France', 'Livres', 45],
  ['2026-02-15', 'France', 'Jeux', 70],
  ['2026-02-11', 'Belgique', 'Jeux', 15],
  ['2026-02-11', 'Belgique', 'Livres', 50],
  ['2026-02-24', 'Belgique', 'Jeux', 25],
]

/**
 * The 13 sales, frozen: the library never modifies what it receives.
 */
export const sales: Rows = freeze(
  SALES.map(([sold_at, country, shelf, amount]) => ({ sold_at, country, shelf, amount })),
)

/**
 * Lets the pending tasks run.
 */
export const settled = () => new Promise<void>((resolve) => setTimeout(resolve, 0))
