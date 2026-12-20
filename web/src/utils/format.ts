/**
 * Formats of the volumes, durations and instants, in the language of the
 * interface.
 */

import { i18n } from '@/i18n'

/**
 * Number in the notation of the language shown (`50 000` in French).
 *
 * @param value Number.
 */
export function formatNumber(value: number): string {
  return value.toLocaleString(i18n.global.locale.value)
}

/**
 * Formats a data volume in the unit that suits it: bytes, then kB, MB, GB and
 * TB (by 1,000), with one decimal beyond the byte. Units follow the language
 * of the interface (o, ko, Mo in French; B, kB, MB elsewhere).
 *
 * @param bytes Volume in bytes.
 */
export function formatBytes(bytes: number): string {
  const { t } = i18n.global
  const units = [
    t('format.unit.kilobyte'),
    t('format.unit.megabyte'),
    t('format.unit.gigabyte'),
    t('format.unit.terabyte'),
  ]
  if (bytes < 1000) {
    return `${Math.round(Math.max(0, bytes))} ${t('format.unit.byte')}`
  }
  let value = bytes / 1000
  let unit = 0
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000
    unit++
  }
  return `${value.toLocaleString(i18n.global.locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} ${units[unit]}`
}

/**
 * Formats a duration in the unit that suits it: microseconds under the
 * millisecond, milliseconds under the second, seconds (one decimal) under the
 * minute, minutes and seconds under the hour, then hours and minutes.
 *
 * @param milliseconds Duration.
 */
export function formatDuration(milliseconds: number): string {
  const duration = Math.max(0, milliseconds)
  if (duration < 1) {
    return `${Math.round(duration * 1000)} µs`
  }
  if (duration < 1000) {
    return `${Math.round(duration)} ms`
  }
  if (duration < 60_000) {
    const seconds = Math.floor(duration / 100) / 10
    return `${seconds.toLocaleString(i18n.global.locale.value, { minimumFractionDigits: 1 })} s`
  }
  const pad = (value: number) => String(value).padStart(2, '0')
  const totalSeconds = Math.floor(duration / 1000)
  if (totalSeconds < 3600) {
    return `${Math.floor(totalSeconds / 60)} min ${pad(totalSeconds % 60)} s`
  }
  return `${Math.floor(totalSeconds / 3600)} h ${pad(Math.floor(totalSeconds / 60) % 60)} min`
}

/**
 * Formats an instant to the second, in local time and in the language of the
 * interface: "20/10/2026 14:32:05".
 *
 * @param milliseconds Instant, in milliseconds since the Unix epoch.
 */
export function formatInstant(milliseconds: number): string {
  return new Date(milliseconds).toLocaleString(i18n.global.locale.value)
}
