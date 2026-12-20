import { describe, expect, it } from 'vitest'

import {
  formatBytes,
  formatDate,
  formatDuration,
  formatElapsed,
  formatInstant,
  formatPercent,
} from '../format'

describe('format', () => {
  it('formats the volumes', () => {
    expect(formatBytes(0)).toBe('0 o')
    expect(formatBytes(999)).toBe('999 o')
    expect(formatBytes(1000)).toBe('1,0 ko')
    expect(formatBytes(1_234_567)).toBe('1,2 Mo')
    expect(formatBytes(5_600_000_000)).toBe('5,6 Go')
  })

  it('formats the durations', () => {
    expect(formatDuration(0.25)).toBe('250 µs')
    expect(formatDuration(0.9994)).toBe('999 µs')
    expect(formatDuration(42)).toBe('42 ms')
    expect(formatDuration(999)).toBe('999 ms')
    expect(formatDuration(1000)).toBe('1,0 s')
    expect(formatDuration(12345)).toBe('12,3 s')
    expect(formatDuration(59_999)).toBe('59,9 s')
    expect(formatDuration(60_000)).toBe('1 min 00 s')
    expect(formatDuration(187_400)).toBe('3 min 07 s')
    expect(formatDuration(3_600_000)).toBe('1 h 00 min')
    expect(formatDuration(3_725_000)).toBe('1 h 02 min')
  })

  it('formats an instant to the second, in local time', () => {
    expect(formatInstant(new Date(2026, 9, 20, 14, 32, 5, 900).getTime())).toBe(
      '20/10/2026 14:32:05',
    )
  })

  it('formats a share as a percentage', () => {
    expect(formatPercent(0.254)).toMatch(/^25\s%$/)
    expect(formatPercent(1)).toMatch(/^100\s%$/)
  })

  it('formats a date in full, in UTC', () => {
    expect(formatDate('2026-12-18')).toBe('18 décembre 2026')
    expect(formatDate('2026-12-18T23:30:00Z')).toBe('18 décembre 2026')
    expect(formatDate('not a date')).toBe('not a date')
  })

  it('formats the time elapsed in the largest unit', () => {
    const now = Date.UTC(2026, 11, 20, 12, 0, 0)
    const at = (seconds: number): number => now / 1000 - seconds
    expect(formatElapsed(at(10), now)).toBe('maintenant')
    expect(formatElapsed(at(5 * 60), now)).toBe('il y a 5 minutes')
    expect(formatElapsed(at(3 * 3600 + 120), now)).toBe('il y a 3 heures')
    expect(formatElapsed(at(2 * 86400), now)).toBe('avant-hier')
  })
})
