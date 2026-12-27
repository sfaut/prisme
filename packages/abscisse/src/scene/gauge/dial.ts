/**
 * The dial of a gauge: its bounds, and the rings that share it.
 */

import { given } from '../../settings/words'
import { ChartError } from '../../messages'
import type { Model } from '../model'
import { nameOfValue, paint } from '../paint'
import type { Value } from '../../contracts/data'
import { textOfX, writerOf } from '../kinds'
import type { Setting } from '../setting'

/**
 * A ring: a figure, and what it stands for.
 */
export interface Ring {
  /**
   * Name in the data, by which the settings call it.
   */
  name: string

  /**
   * Name shown.
   */
  label: string
  field: string
  x: Value
  value: number | null
  color: string
}

/**
 * The rings: one per value of X, or one per measure.
 *
 * @param model Figures.
 * @param setting Settings and texts.
 */
export function ringsOf(model: Model, { spec, options, format }: Setting): Ring[] {
  const { series, x } = model
  if (spec.x === undefined) {
    return series.map(({ name, label, field, color, values }) => ({
      name,
      label,
      field,
      x: null,
      value: values[0] ?? null,
      color: paint(options, color, name),
    }))
  }
  return x.map((value, place) => ({
    name: nameOfValue(value),
    label: textOfX(model, place, writerOf(format, spec.x, 'label')),
    field: series[0]?.field ?? '',
    x: value,
    value: series[0]?.empty[place] === true ? null : (series[0]?.values[place] ?? null),
    color: paint(options, place, nameOfValue(value)),
  }))
}

/**
 * The round number at or after a value: 1, 2, 2.5 or 5, followed by zeros.
 *
 * @param value Value above 0.
 */
export function roundUp(value: number): number {
  const power = 10 ** Math.floor(Math.log10(value))
  const step = [1, 2, 2.5, 5, 10].find((one) => one * power >= value * (1 - 1e-9)) ?? 10
  return Number((step * power).toPrecision(12))
}

/**
 * Bounds of the dial: those given, else 0 and the round number after all that it shows.
 *
 * @param rings Rings.
 * @param setting Settings.
 * @throws ChartError When the greatest value is not above the lowest one.
 */
export function dialBoundsOf(
  rings: readonly Ring[],
  { options }: Setting,
): readonly [number, number] {
  const { min, zones, targets } = options.gauge
  const max = given(options.gauge.max)
  if (max !== null) {
    if (max <= min) throw new ChartError('gauge-bounds', { min, max })
    return [min, max]
  }
  // The zones make the dial: a round number beyond them would leave a gap.
  const ends = zones.map(({ to }) => to)
  const shown = [...rings.map(({ value }) => value ?? min), ...targets.map(({ at }) => at ?? min)]
  const highest = Math.max(min, ...ends, ...shown)
  if (ends.length > 0 && highest === Math.max(...ends)) return [min, highest]
  if (highest > 0) return [min, Math.max(roundUp(highest), min + Number.EPSILON)]
  return [min, highest > min ? 0 : min + 1]
}
