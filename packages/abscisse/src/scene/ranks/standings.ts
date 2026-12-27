/**
 * Ranks of the series of a ranking, at each period, or once without any. Equal values have the
 * same rank, and the next one counts them: 1, 1, 3.
 */

import type { ChartTable } from '../../contracts/data'
import type { ChartSpec } from '../../contracts/spec'
import { type Model, modelOf } from '../model'

/**
 * What a ranking draws, ready to be placed.
 */
export interface RankModel {
  /**
   * Figures: one value of X per period, or a single one without a name.
   */
  figures: Model

  /**
   * Whether there are no periods: the ranking is a podium.
   */
  alone: boolean

  /**
   * Rank of each series at each period, `null` without a figure.
   */
  ranks: (number | null)[][]

  /**
   * Row of each series at each period, from 1: that of its rank, two equal ones standing one under
   * the other.
   */
  rows: (number | null)[][]
}

/**
 * Prepares a table whose groups are X if any, then the series.
 *
 * @param table Answer of the provider, checked.
 * @param spec What to draw.
 * @throws ChartError When a point has several values.
 */
export function rankingOf(table: ChartTable, spec: ChartSpec): RankModel {
  const alone = spec.x === undefined
  const [names] = table.columns
  const once = { name: '', type: 'text' as const, values: names?.values.map(() => null) ?? [] }
  const whole = alone ? { ...table, columns: [once, ...table.columns] } : table
  const figures = modelOf(whole, spec)
  const { series, x } = figures
  const ranks = series.map(() => x.map((): number | null => null))
  const rows = series.map(() => x.map((): number | null => null))
  const way = spec.best === 'lowest' ? 1 : -1
  x.forEach((_, place) => {
    const ranked = series.flatMap(({ values, absent }, index) => {
      const value = absent[place] === true ? null : (values[place] ?? null)
      return value === null ? [] : [{ index, value }]
    })
    // Two equal ones stay in the order of the period before.
    const before = (index: number) => rows[index]?.[place - 1] ?? Infinity
    ranked.sort((a, b) => {
      if (a.value !== b.value) return way * (a.value - b.value)
      return before(a.index) < before(b.index) ? -1 : before(a.index) > before(b.index) ? 1 : 0
    })
    let rank = 0
    ranked.forEach(({ index, value }, order) => {
      if (order === 0 || value !== ranked[order - 1]?.value) rank = order + 1
      const [own, row] = [ranks[index], rows[index]]
      if (own !== undefined) own[place] = rank
      if (row !== undefined) row[place] = order + 1
    })
  })
  return { figures, alone, ranks, rows }
}

/**
 * Whether a rank is among those shown.
 *
 * @param rank Rank, `null` without one.
 * @param top Ranks shown, 0 for all.
 */
export function isShown(rank: number | null | undefined, top: number): rank is number {
  return rank !== null && rank !== undefined && (top === 0 || rank <= top)
}
