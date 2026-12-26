/**
 * Dates of the library of the documents: when a document changed, and the time
 * left before the purge of a closed draft.
 */

/**
 * Fraction of its retention under which a closed draft is about to be
 * purged: its time left is then shown as a warning.
 */
const PURGE_SOON = 0.2

import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Code of the language shown, for the notation of the dates.
 */
function locale(): string {
  return i18n.global.locale.value
}

/**
 * Formats an instant for the library: day, month and time, with the year when it
 * is not the current one.
 *
 * @param iso Instant, in ISO 8601.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function formatMoment(iso: string, now: number): string {
  const moment = new Date(iso)
  const sameYear = moment.getFullYear() === new Date(now).getFullYear()
  return moment.toLocaleString(locale(), {
    day: '2-digit',
    month: '2-digit',
    ...(sameYear ? {} : { year: 'numeric' }),
    hour: '2-digit',
    minute: '2-digit',
  })
}

/**
 * Formats the time left before a purge: days and hours from one day, hours
 * and minutes from one hour, minutes under; "moins d’une minute" at the end.
 *
 * @param milliseconds Time left, in milliseconds.
 */
export function formatRemaining(milliseconds: number): string {
  const minutes = Math.floor(Math.max(0, milliseconds) / 60_000)
  if (minutes < 1) {
    return t('library.dates.less_than_minute')
  }
  if (minutes < 60) {
    return t('library.dates.minutes', { minutes })
  }
  if (minutes < 1440) {
    return t('library.dates.hours_minutes', {
      hours: Math.floor(minutes / 60),
      minutes: String(minutes % 60).padStart(2, '0'),
    })
  }
  return t('library.dates.days_hours', {
    days: Math.floor(minutes / 1440),
    hours: Math.floor((minutes % 1440) / 60),
  })
}

/**
 * Formats a past instant for the library: relative up to yesterday ("il y a
 * 38 min", "il y a 4 h", "hier à 17:48"), then the date and time as
 * `formatMoment` writes them ("le 28/11 09:10").
 *
 * @param iso Instant, in ISO 8601.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function formatWhen(iso: string, now: number): string {
  const moment = new Date(iso)
  const minutes = Math.floor(Math.max(0, now - moment.getTime()) / 60_000)
  if (minutes < 1) {
    return t('library.dates.now')
  }
  if (minutes < 60) {
    return t('library.dates.minutes_ago', { minutes })
  }
  const today = new Date(now)
  today.setHours(0, 0, 0, 0)
  if (moment.getTime() >= today.getTime()) {
    return t('library.dates.hours_ago', { hours: Math.floor(minutes / 60) })
  }
  const yesterday = new Date(today)
  yesterday.setDate(yesterday.getDate() - 1)
  if (moment.getTime() >= yesterday.getTime()) {
    const time = moment.toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' })
    return t('library.dates.yesterday', { time })
  }
  return t('library.dates.on', { moment: formatMoment(iso, now) })
}

/**
 * Time left before the purge of a closed draft, as the list of the library
 * shows it, with a warning tone when less than a fifth of the retention is
 * left: the user sees what they would lose by waiting.
 *
 * @param purgeAt Date of the purge, in ISO 8601.
 * @param retentionDays Retention of the closed documents, in days.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function purgeNotice(
  purgeAt: string,
  retentionDays: number,
  now: number,
): { text: string; soon: boolean } {
  const left = new Date(purgeAt).getTime() - now
  return {
    text: t('library.dates.purge', { remaining: formatRemaining(left) }),
    soon: left < retentionDays * 86_400_000 * PURGE_SOON,
  }
}
