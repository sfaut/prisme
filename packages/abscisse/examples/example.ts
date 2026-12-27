/**
 * What an example shows, and the sales that several of them draw.
 */

import type { ChartOptions, ChartSpec, Columns, Rows } from 'abscisse'

/**
 * An example.
 */
export interface Example {
  title: string
  text: string
  data: Rows | Columns
  spec: ChartSpec
  options?: ChartOptions
}

const COUNTRIES = ['France', 'Belgium', 'Spain', 'Italy']

/**
 * Sales of two years, always the same: one to three a day, dated to the minute.
 */
export const SALES: Rows = Array.from({ length: 1400 }, (_, sale) => {
  const minutes = Math.floor((sale * 731 * 1440) / 1400) + ((sale * 7919) % 600)
  const date = new Date(Date.UTC(2025, 0, 4) + minutes * 60_000)
  const country = COUNTRIES[(sale * 7 + Math.floor(sale / 5)) % 4] ?? ''
  const season = 1 + 0.4 * Math.sin((minutes / 525_600) * 2 * Math.PI)
  const amount = Math.round(
    (20 + ((sale * 137) % 90)) * season * (1 + COUNTRIES.indexOf(country) / 5),
  )
  return { sold_at: date.toISOString().slice(0, 16), country, amount }
})

/**
 * The same sales, without the first days of a third year.
 */
export const TWO_YEARS: Rows = SALES.filter(({ sold_at }) => String(sold_at) < '2027')
