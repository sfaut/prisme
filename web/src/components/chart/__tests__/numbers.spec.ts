import type { ChartSpec } from 'abscisse'
import { afterEach, describe, expect, it } from 'vitest'

import { i18n } from '@/i18n'

import { chartFormat } from '../numbers'

const SPEC: ChartSpec = {
  kind: 'bar',
  x: { field: 'day', period: 'month' },
  y: [{ field: 'sales', compute: 'sum' }],
}

/**
 * Writes with plain spaces: those of `Intl` cannot be told apart by eye.
 *
 * @param text Text written.
 */
const plain = (text: string | undefined) => text?.replace(/\s/g, ' ')

afterEach(() => {
  i18n.global.locale.value = 'fr'
})

describe('chartFormat', () => {
  it('shortens the large numbers where the setting says', () => {
    const everywhere = chartFormat(SPEC, { compact: 'everywhere', 'compact.digits': 1 })
    expect(plain(everywhere(1234567, 'sales', 'tooltip'))).toBe('1,2 M')
    expect(plain(everywhere(950, 'sales', 'tooltip'))).toBe('950')
    const axes = chartFormat(SPEC, { compact: 'axes' })
    expect(plain(axes(12000, 'sales', 'axis'))).toBe('12 k')
    expect(plain(axes(12000, 'sales', 'label'))).toBe('12 000')
  })

  it('keeps two ticks of an axis different, whatever the decimals asked', () => {
    const format = chartFormat(SPEC, { compact: 'axes', 'compact.digits': 0, digits: '0' })
    expect(plain(format(1200, 'sales', 'axis'))).toBe('1,2 k')
    expect(plain(format(0.25, 'sales', 'axis'))).toBe('0,25')
    expect(plain(format(0.25, 'sales', 'label'))).toBe('0')
  })

  it('writes the currency on the figures alone', () => {
    const format = chartFormat({ ...SPEC, x: { field: 'customers' } }, { digits: '2' }, 'EUR')
    expect(plain(format(3, 'sales', 'tooltip'))).toBe('3,00 €')
    expect(format(2026, 'customers', 'tick')).toBe('2026')
  })

  it('writes the currency along X in a histogram, whose Y counts rows', () => {
    const spec: ChartSpec = {
      kind: 'histogram',
      x: { field: 'sales' },
      y: [{ field: 'rows', compute: 'sum' }],
    }
    const format = chartFormat(spec, {}, 'EUR')
    expect(plain(format(100, 'sales', 'axis'))).toBe('100 €')
    expect(format(100, 'rows', 'axis')).toBe('100')
  })

  it('writes a number without the noise of its last digits', () => {
    expect(chartFormat(SPEC, {})(0.1 + 0.2, 'sales', 'tooltip')).toBe('0,3')
  })

  it.each([
    ['2026-01', 'tick', 'janv.'],
    ['2026-01', 'tooltip', 'janvier 2026'],
    ['2026-01-04', 'tooltip', '4 janvier 2026'],
    ['2026-Q1', 'tick', 'T1'],
    ['2026-Q1', 'tooltip', 'T1 2026'],
    ['2026-01-04T10', 'tick', '10:00'],
    ['2026', 'tier', '2026'],
    ['202X', 'tick', '202X'],
  ] as const)('writes the date %s at the place %s', (name, place, text) => {
    expect(plain(chartFormat(SPEC, {})(name, 'day', place))).toBe(text)
  })

  it('leaves a text that looks like a date in a column of texts', () => {
    const spec: ChartSpec = { ...SPEC, x: { field: 'reference' } }
    expect(chartFormat(spec, {})('2026-01', 'reference', 'tick')).toBe('2026-01')
  })

  it('names the days beside a calendar', () => {
    const spec = { kind: 'heatmap' as const, x: { field: 'day', step: 'day' as const }, y: [] }
    expect(chartFormat(spec, {})(1, 'day', 'day-of-week')).toBe('lun.')
  })

  it('names the parts of a date in the language shown', () => {
    const spec: ChartSpec = { ...SPEC, x: { field: 'day', part: 'month' } }
    i18n.global.locale.value = 'en'
    expect(chartFormat(spec, {})(1, 'day', 'tick')).toBe('Jan')
  })
})
