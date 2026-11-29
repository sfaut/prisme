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
 * Longest excerpt of a query in the menu, in characters.
 */
const EXCERPT_LENGTH = 60

/**
 * Lines of a query shown in the tooltip of its entry.
 */
const PREVIEW_LINES = 10

/**
 * Excerpt of the query of a closed editor, on one line: the blanks reduced
 * to single spaces, cut with an ellipsis. Empty for an empty query.
 *
 * @param sql Beginning of the query, as the server sends it.
 */
export function closedEditorExcerpt(sql: string): string {
  const text = sql.replace(/\s+/g, ' ').trim()
  return text.length > EXCERPT_LENGTH ? `${text.slice(0, EXCERPT_LENGTH)}…` : text
}

/**
 * First lines of the query of a closed editor, for a tooltip: the empty
 * lines around are dropped, an ellipsis ends a longer text. Empty for an
 * empty query.
 *
 * @param sql Beginning of the query, as the server sends it.
 */
export function closedEditorPreview(sql: string): string {
  const lines = sql.trim().split(/\r\n|\n|\r/)
  const shown = lines.slice(0, PREVIEW_LINES).join('\n')
  return lines.length > PREVIEW_LINES ? `${shown}\n…` : shown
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
