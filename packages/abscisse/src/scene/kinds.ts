/**
 * What the kinds drawn along an axis have in common.
 */

import type { ValueFormat } from '../contracts/chart'
import type { ChartSpec } from '../contracts/spec'
import type { Model } from './model'

/**
 * Whether a kind draws bars, which start at 0 and take a room of their own on X.
 *
 * @param spec What is drawn.
 */
export function hasBars({ kind }: ChartSpec): boolean {
  return kind === 'bars' || kind === 'histogram'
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
 * Writes a value of X: a class by its two bounds, a value missing by a dash.
 *
 * @param model Figures.
 * @param place Place on X.
 * @param write Writes a value.
 */
export function writeX(
  { x, classes }: Pick<Model, 'x' | 'classes'>,
  place: number,
  write: (value: Parameters<ValueFormat>[0]) => string,
): string {
  const own = classes?.[place]
  if (own !== undefined) return `${write(own.from)} – ${write(own.to)}`
  const value = x[place] ?? null
  return value === null ? '—' : write(value)
}
