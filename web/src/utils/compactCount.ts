/**
 * Short form of a count, for a place where an order of magnitude is enough
 * (row count of a table in the object navigator).
 *
 * Below 1,000 the count is exact; above, compact notation with one
 * decimal at most, in the language of the interface: `345`, `1,3 k`, `4,5 M`,
 * `1,2 Md` in French. The space before the unit is non-breaking, so the count
 * never wraps.
 */

import { i18n } from '@/i18n'

/**
 * Formatter of the counts of a language, created once per language.
 */
const COMPACT = new Map<string, Intl.NumberFormat>()

/**
 * Writes a count in its short form.
 *
 * @param count Count, a non-negative integer.
 */
export function compactCount(count: number): string {
  const language = i18n.global.locale.value
  let format = COMPACT.get(language)
  if (format === undefined) {
    format = new Intl.NumberFormat(language, { notation: 'compact', maximumFractionDigits: 1 })
    COMPACT.set(language, format)
  }
  return format.format(count)
}
