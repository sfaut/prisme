/**
 * Dates of the library of the editors: when an editor changed, and the time
 * left before the purge of a closed draft.
 */

/**
 * Fraction of its retention under which a closed draft is about to be
 * purged: its time left is then shown as a warning.
 */
const PURGE_SOON = 0.2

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
  return moment.toLocaleString('fr-FR', {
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
    return 'moins d’une minute'
  }
  if (minutes < 60) {
    return `${minutes} min`
  }
  if (minutes < 1440) {
    return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')} min`
  }
  return `${Math.floor(minutes / 1440)} j ${Math.floor((minutes % 1440) / 60)} h`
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
    return 'à l’instant'
  }
  if (minutes < 60) {
    return `il y a ${minutes} min`
  }
  const today = new Date(now)
  today.setHours(0, 0, 0, 0)
  if (moment.getTime() >= today.getTime()) {
    return `il y a ${Math.floor(minutes / 60)} h`
  }
  const yesterday = new Date(today)
  yesterday.setDate(yesterday.getDate() - 1)
  if (moment.getTime() >= yesterday.getTime()) {
    const time = moment.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
    return `hier à ${time}`
  }
  return `le ${formatMoment(iso, now)}`
}

/**
 * Time left before the purge of a closed draft, as the list of the library
 * shows it, with a warning tone when less than a fifth of the retention is
 * left: the user sees what they would lose by waiting.
 *
 * @param purgeAt Date of the purge, in ISO 8601.
 * @param retentionDays Retention of the closed editors, in days.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function purgeNotice(
  purgeAt: string,
  retentionDays: number,
  now: number,
): { text: string; soon: boolean } {
  const left = new Date(purgeAt).getTime() - now
  return {
    text: `purge dans ${formatRemaining(left)}`,
    soon: left < retentionDays * 86_400_000 * PURGE_SOON,
  }
}
