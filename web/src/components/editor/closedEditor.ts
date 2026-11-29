/**
 * Details of a closed editor in the menu that reopens it: when it was
 * created and closed, and the time left before its purge, so that the user
 * sees what they would lose by waiting.
 */
import type { ClosedEditor } from '@/api/generated/ClosedEditor'

/**
 * Formats an instant for the menu: day, month and time, with the year when it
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
 * Line of details of a closed editor: creation, closing, time left before
 * its purge.
 *
 * @param editor Closed editor.
 * @param now Current instant, in milliseconds since the Unix epoch.
 */
export function closedEditorDetails(editor: ClosedEditor, now: number): string {
  const created = formatMoment(editor.created_at, now)
  const closed = formatMoment(editor.closed_at, now)
  const left = formatRemaining(new Date(editor.purge_at).getTime() - now)
  return `Créé le ${created} · fermé le ${closed} · purge dans ${left}`
}
