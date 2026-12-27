/**
 * Zones of a gauge, saved as texts in the list of a setting: the end of each zone, its color and its
 * name, `50|#16a34a|Calm`. A zone starts where the one before it ends, the first one at the start of
 * the dial.
 */

import type { GaugeOptions } from 'abscisse'

/**
 * A zone, as it is typed: its end is empty until a number is given.
 */
export interface Zone {
  to: string
  color: string
  label: string
}

/**
 * Reads a zone saved, `null` when it is none.
 *
 * @param text Text saved.
 */
export function readZone(text: string): Zone | null {
  const [, to, color, label] =
    /^(-?\d*\.?\d*(?:e[+-]?\d+)?)\|(#[0-9a-f]{6})\|(.*)$/i.exec(text) ?? []
  return to === undefined || color === undefined ? null : { to, color, label: label ?? '' }
}

/**
 * Writes a zone to save it.
 *
 * @param zone Zone.
 */
export function writeZone({ to, color, label }: Zone): string {
  return `${to}|${color}|${label}`
}

/**
 * Zones of a dial for Abscisse, one after another; those without an end wait for it.
 *
 * @param texts Zones saved.
 * @param start Start of the dial.
 */
export function zonesOf(
  texts: readonly string[],
  start: number,
): NonNullable<GaugeOptions['zones']> {
  const zones = texts
    .map(readZone)
    .filter((zone) => zone !== null && zone.to !== '' && Number.isFinite(Number(zone.to)))
    .map((zone) => ({ ...zone!, to: Number(zone!.to) }))
    .filter(({ to }) => to > start)
    .sort((a, b) => a.to - b.to)
  return zones.map(({ to, color, label }, rank) => ({
    from: zones[rank - 1]?.to ?? start,
    to,
    color,
    label,
  }))
}
