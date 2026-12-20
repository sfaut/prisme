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

/**
 * Share as a percentage, in the notation of the language shown ("42 %" in French, "42%" in
 * English).
 *
 * @param share Share, from 0 to 1.
 */
export function formatPercent(share: number): string {
  return new Intl.NumberFormat(i18n.global.locale.value, {
    style: 'percent',
    maximumFractionDigits: 0,
  }).format(share)
}

/**
 * Date, in full, in the language of the interface ("18 décembre 2026").
 *
 * @param date Date written as `2026-12-18`, or as an ISO instant.
 * @returns The date formatted; the text itself if it is not a date.
 */
export function formatDate(date: string): string {
  const parsed = new Date(date)
  if (Number.isNaN(parsed.getTime())) {
    return date
  }
  return parsed.toLocaleDateString(i18n.global.locale.value, {
    dateStyle: 'long',
    timeZone: 'UTC',
  })
}

/**
 * Time elapsed since an instant, as a phrase of the language shown ("il y a 3 heures"), in the
 * largest unit that holds it.
 *
 * @param seconds Instant, in seconds since the Unix epoch.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function formatElapsed(seconds: number, now: number = Date.now()): string {
  const elapsed = Math.max(0, Math.round(now / 1000 - seconds))
  const format = new Intl.RelativeTimeFormat(i18n.global.locale.value, { numeric: 'auto' })
  if (elapsed < 60) {
    return format.format(0, 'second')
  }
  if (elapsed < 3600) {
    return format.format(-Math.floor(elapsed / 60), 'minute')
  }
  if (elapsed < 86400) {
    return format.format(-Math.floor(elapsed / 3600), 'hour')
  }
  return format.format(-Math.floor(elapsed / 86400), 'day')
}
