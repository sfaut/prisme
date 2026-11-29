import { describe, expect, it } from 'vitest'

import type { ClosedEditor } from '@/api/generated/ClosedEditor'

import {
  closedEditorDetails,
  closedEditorExcerpt,
  closedEditorPreview,
  formatMoment,
  formatRemaining,
} from '../closedEditor'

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

describe('closedEditorExcerpt', () => {
  it('puts the query on one line with single spaces', () => {
    expect(closedEditorExcerpt('\n SELECT *\n\tFROM   orders\n')).toBe('SELECT * FROM orders')
  })

  it('cuts a long query with an ellipsis, and tells nothing of an empty one', () => {
    const excerpt = closedEditorExcerpt(`SELECT ${'a, '.repeat(40)}b`)
    expect(excerpt).toHaveLength(61)
    expect(excerpt.endsWith('…')).toBe(true)
    expect(closedEditorExcerpt(' \n ')).toBe('')
  })
})

describe('closedEditorPreview', () => {
  it('keeps the lines as written, without the empty lines around', () => {
    expect(closedEditorPreview('\n\nSELECT *\r\n  FROM orders\n')).toBe('SELECT *\n  FROM orders')
  })

  it('keeps ten lines, then an ellipsis', () => {
    const sql = Array.from({ length: 12 }, (_, index) => `line ${index + 1}`).join('\n')
    const lines = closedEditorPreview(sql).split('\n')
    expect(lines).toHaveLength(11)
    expect([lines[9], lines[10]]).toEqual(['line 10', '…'])
    expect(closedEditorPreview('')).toBe('')
  })
})

describe('closedEditorDetails', () => {
  it('gives the creation, the closing and the time left before the purge', () => {
    const editor: ClosedEditor = {
      id: 1,
      name: '',
      sql: 'SELECT 1',
      created_at: local(2026, 11, 14, 10, 5),
      closed_at: local(2026, 11, 28, 18, 0),
      purge_at: local(2026, 11, 29, 18, 0),
    }
    expect(closedEditorDetails(editor, NOW)).toBe(
      'Créé le 14/11 10:05 · fermé le 28/11 18:00 · purge dans 6 h 00 min',
    )
  })
})
