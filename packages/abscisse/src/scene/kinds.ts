/**
 * What the kinds drawn along an axis have in common.
 */

import type { ValueFormat, TextPlace } from '../contracts/chart'
import type { ChartSpec, Dimension } from '../contracts/spec'
import type { Model } from './model'

/**
 * Whether a kind draws bars, which start at 0 and take a room of their own on X.
 *
 * @param spec What is drawn.
 */
export function hasBars({ kind }: ChartSpec): boolean {
  return kind === 'bar' || kind === 'histogram'
}

/**
 * Whether the figures start at 0, since a length or an area tells them.
 *
 * @param spec What is drawn.
 */
export function startsAtZero(spec: ChartSpec): boolean {
  return hasBars(spec) || spec.kind === 'radar'
}

/**
 * Writes the values of a column that groups the rows: `format`, told which part of a date they
 * stand for.
 *
 * @param format Writes a value.
 * @param dimension Column.
 * @param place Where the values are written.
 */
export function writerOf(
  format: ValueFormat,
  dimension: Dimension | undefined,
  place: TextPlace,
): (value: number | string) => string {
  const { field = '', part } = dimension ?? {}
  return (value) => format(value, field, place, part)
}

/**
 * Writes a value of X: a bin by its two bounds, a value missing by a dash.
 *
 * @param model Figures.
 * @param place Place on X.
 * @param write Writes a value.
 */
export function textOfX(
  { x, bins }: Pick<Model, 'x' | 'bins'>,
  place: number,
  write: (value: Parameters<ValueFormat>[0]) => string,
): string {
  const own = bins?.[place]
  if (own !== undefined) return `${write(own.from)} – ${write(own.to)}`
  const value = x[place] ?? null
  return value === null ? '—' : write(value)
}
