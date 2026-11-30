import { describe, expect, it } from 'vitest'

import type { ClosedEditor } from '@/api/generated/ClosedEditor'

import { closedEditorDetails, formatMoment, formatRemaining, formatWhen } from '../closedEditor'

const NOW = new Date(2026, 10, 29, 12, 0, 0).getTime()

/**
 * Instant of the local time, in ISO 8601.
 */
function local(year: number, month: number, day: number, hour: number, minute: number): string {
  return new Date(year, month - 1, day, hour, minute).toISOString()
}

describe('formatRemaining', () => {
  it('counts minutes under an hour, hours and minutes under a day, days and hours beyond', () => {
    expect(formatRemaining(45 * 60_000)).toBe('45 min')
    expect(formatRemaining((3 * 60 + 5) * 60_000)).toBe('3 h 05 min')
    expect(formatRemaining((2 * 24 * 60 + 5 * 60 + 30) * 60_000)).toBe('2 j 5 h')
  })

  it('does not go negative', () => {
    expect(formatRemaining(30_000)).toBe('moins d’une minute')
    expect(formatRemaining(-5_000)).toBe('moins d’une minute')
  })
})

describe('formatMoment', () => {
  it('leaves out the year of the current year only', () => {
    expect(formatMoment(local(2026, 11, 14, 16, 20), NOW)).toBe('14/11 16:20')
    expect(formatMoment(local(2025, 3, 2, 9, 5), NOW)).toBe('02/03/2025 09:05')
  })
})

describe('formatWhen', () => {
  it('is relative up to yesterday', () => {
    expect(formatWhen(new Date(NOW - 20_000).toISOString(), NOW)).toBe('à l’instant')
    expect(formatWhen(new Date(NOW - 38 * 60_000).toISOString(), NOW)).toBe('il y a 38 min')
    expect(formatWhen(local(2026, 11, 29, 8, 0), NOW)).toBe('il y a 4 h')
    expect(formatWhen(local(2026, 11, 28, 17, 48), NOW)).toBe('hier à 17:48')
  })

  it('gives the date and time beyond yesterday', () => {
    expect(formatWhen(local(2026, 11, 27, 9, 15), NOW)).toBe('le 27/11 09:15')
    expect(formatWhen(local(2025, 3, 2, 9, 5), NOW)).toBe('le 02/03/2025 09:05')
  })
})

describe('closedEditorDetails', () => {
  const editor: ClosedEditor = {
    id: 1,
    name: '',
    sql: 'SELECT 1',
    created_at: local(2026, 11, 14, 10, 5),
    closed_at: local(2026, 11, 28, 18, 0),
    purge_at: local(2026, 11, 29, 18, 0),
  }

  it('gives the creation, the closing and the time left before the purge', () => {
    expect(closedEditorDetails(editor, NOW)).toEqual([
      { text: 'Créé le 14/11 10:05' },
      { text: 'Fermé hier à 18:00' },
      { text: 'Purge dans 6 h 00 min', tone: undefined },
    ])
  })

  it('warns when the purge is close', () => {
    const soon = new Date(local(2026, 11, 29, 17, 0)).getTime()
    expect(closedEditorDetails(editor, soon)[2]?.tone).toBe('warning')
  })
})
