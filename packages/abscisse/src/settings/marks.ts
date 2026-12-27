/**
 * Rules of what a gauge shows on its dial.
 */

import type { GaugeBand, GaugeTarget } from '../contracts/options'
import { color, isRecord, number, refused, refuseUnknown, text } from './rules'

/**
 * Reads a zone of a dial.
 *
 * @param value Zone given.
 * @param path Its name.
 */
export function readBand(value: unknown, path: string): Required<GaugeBand> {
  if (!isRecord(value)) throw refused(path, value, '{ from: 0, to: 50, color: "#16a34a" }')
  refuseUnknown(value, ['from', 'to', 'color', 'label'], path)
  const from = number(0).read(value.from, `${path}.from`)
  return {
    from,
    to: number(0, from).read(value.to, `${path}.to`),
    color: color('#000000').read(value.color, `${path}.color`),
    label: value.label === undefined ? '' : text('').read(value.label, `${path}.label`),
  }
}

/**
 * Reads a value to reach.
 *
 * @param value Target given.
 * @param path Its name.
 */
export function readTarget(value: unknown, path: string): Required<GaugeTarget> {
  if (!isRecord(value)) throw refused(path, value, '{ at: 80 }')
  refuseUnknown(value, ['at', 'label', 'color'], path)
  return {
    at: number(0).read(value.at, `${path}.at`),
    label: value.label === undefined ? '' : text('').read(value.label, `${path}.label`),
    color: value.color === undefined ? '' : color('').read(value.color, `${path}.color`),
  }
}
