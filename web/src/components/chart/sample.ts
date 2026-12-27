/**
 * Figures made up for the preview of the preferences: one chart per kind, which shows what the
 * settings change (a point without a value, slices of dates cut at both ends, small slices).
 */

import { type ChartSpec, type DataProvider, dataProvider } from 'abscisse'

import { i18n } from '@/i18n'

import { type ChartKind, drawnAs } from './settings/kinds'

const t = i18n.global.t

/**
 * Countries of the sales, named in the language shown.
 */
const COUNTRIES = 'FR BE DE ES IT CH NL PT AT PL SE DK FI IE GR CZ HU RO BG HR SK SI LT LV'.split(
  ' ',
)

/**
 * Series shown while no palette is being made.
 */
const SERIES = 4

/**
 * What to draw, and with which figures.
 */
export interface ChartSample {
  spec: ChartSpec
  provider: DataProvider
}

/**
 * Amount of the sales of a country at a month: a wave that no two countries share.
 *
 * @param country Rank of the country.
 * @param month Rank of the month.
 */
function amount(country: number, month: number): number {
  const wave = Math.sin(month / 2 + country * 1.7) + 0.4 * Math.sin(month * 1.3 + country)
  return Math.round(5200 / (1 + country * 0.12) + 900 * wave)
}

/**
 * Makes the sample of a kind.
 *
 * @param kind Kind of the chart.
 * @param colors Number of colors to show, those of a palette being made; absent, a few series.
 */
export function sampleOf(kind: ChartKind, colors?: number): ChartSample {
  const names = new Intl.DisplayNames(i18n.global.locale.value, { type: 'region' })
  const countries = COUNTRIES.slice(0, Math.max(3, colors ?? SERIES)).map(
    (code) => names.of(code) ?? code,
  )
  const y = [{ field: 'sales', compute: 'sum', label: t('chart.sample.sales') }]
  const country = { field: 'country', label: t('chart.sample.country') }

  switch (kind) {
    case 'lines': {
      const rows = countries.flatMap((name, rank) =>
        Array.from({ length: 12 }, (_, month) => ({
          day: `2026-${String(month + 1).padStart(2, '0')}-${month === 0 ? 12 : month === 11 ? 20 : 15}`,
          country: name,
          sales: amount(rank, month),
        })).filter((_, month) => rank !== 1 || month !== 5),
      )
      const x = { field: 'day', step: 'month', label: t('chart.sample.month') } as const
      return { spec: { kind, x, y, series: country }, provider: dataProvider(rows) }
    }
    case 'bars': {
      const rows = countries.flatMap((name, rank) =>
        [2024, 2025, 2026].map((year, index) => ({
          year: String(year),
          country: name,
          sales: amount(rank, index * 3) * 4,
        })),
      )
      const x = { field: 'year', label: t('chart.sample.year') }
      return { spec: { kind, x, y, series: country }, provider: dataProvider(rows) }
    }
    case 'pie':
    case 'donut': {
      const shown =
        colors === undefined ? COUNTRIES.slice(0, 9).map((code) => names.of(code)!) : countries
      const rows = shown.map((name, rank) => ({
        country: name,
        sales: colors === undefined ? Math.round(42_000 / 1.7 ** rank) : 1000,
      }))
      return { spec: { kind: 'pie', x: country, y }, provider: dataProvider(rows) }
    }
    case 'histogram': {
      const rows = Array.from({ length: 600 }, (_, index) => ({
        sales: Math.round(260 + 90 * (bell(index) + bell(index + 0.5))),
        rows: 1,
      }))
      const x = { field: 'sales', label: t('chart.sample.sales') }
      return {
        spec: { kind, x, y: [{ field: 'rows', compute: 'sum', label: t('chart.sample.rows') }] },
        provider: dataProvider(rows),
      }
    }
    case 'flows': {
      const from = countries.slice(0, Math.ceil(countries.length / 2) + 1)
      const to = COUNTRIES.slice(12, 16).map((code) => names.of(code)!)
      const rows = from.flatMap((source, rank) =>
        to.map((target, other) => ({ source, target, sales: amount(rank, other * 2) })),
      )
      return {
        spec: {
          kind,
          x: { field: 'source', label: t('chart.sample.country') },
          series: { field: 'target', label: t('chart.sample.destination') },
          y,
        },
        provider: dataProvider(rows),
      }
    }
    case 'funnel': {
      const steps = [
        t('chart.sample.visits'),
        t('chart.sample.baskets'),
        t('chart.sample.orders'),
        t('chart.sample.payments'),
      ]
      const rows = steps.map((step, rank) => ({ step, people: [18_400, 7300, 4100, 3650][rank]! }))
      return {
        spec: {
          kind,
          x: { field: 'step', label: t('chart.data.steps') },
          y: [{ field: 'people', label: t('chart.sample.visitors') }],
        },
        provider: dataProvider(rows),
      }
    }
    case 'radar': {
      const axes = COUNTRIES.slice(12, 18).map((code) => names.of(code)!)
      const rows = countries.flatMap((name, rank) =>
        axes.map((target, other) => ({ country: name, target, sales: amount(rank, other * 2) })),
      )
      const x = { field: 'target', label: t('chart.sample.destination') }
      return { spec: { kind, x, y, series: country }, provider: dataProvider(rows) }
    }
    case 'gauge': {
      const rows = [{ sales: 72 }]
      return { spec: { kind, y }, provider: dataProvider(rows) }
    }
    case 'radial':
    case 'units':
    case 'waffle': {
      const rows = countries.map((name, rank) => ({
        country: name,
        sales: Math.round(90 - (rank * 60) / countries.length),
      }))
      return { spec: { kind: drawnAs(kind), x: country, y }, provider: dataProvider(rows) }
    }
    case 'heatmap': {
      const rows = countries.flatMap((name, rank) =>
        Array.from({ length: 12 }, (_, month) => ({
          day: `2026-${String(month + 1).padStart(2, '0')}-15`,
          country: name,
          sales: amount(rank, month),
        })),
      )
      const x = { field: 'day', step: 'month', label: t('chart.sample.month') } as const
      return { spec: { kind, x, y, series: country }, provider: dataProvider(rows) }
    }
    case 'calendar': {
      const rows = Array.from({ length: 181 }, (_, day) => ({
        day: new Date(Date.UTC(2026, 0, day + 1)).toISOString().slice(0, 10),
        sales: amount(day % 7, day / 9),
      }))
      const x = { field: 'day', step: 'day', label: t('chart.sample.day') } as const
      return { spec: { kind: drawnAs(kind), x, y }, provider: dataProvider(rows) }
    }
    case 'ranks': {
      const shown =
        colors === undefined ? COUNTRIES.slice(0, 6).map((code) => names.of(code)!) : countries
      const rows = shown.flatMap((name, rank) =>
        [2021, 2022, 2023, 2024, 2025, 2026].map((year, index) => ({
          year: String(year),
          country: name,
          sales: amount(rank, index * 2) + rank * 400,
        })),
      )
      const x = { field: 'year', label: t('chart.sample.year') }
      return { spec: { kind, x, y, series: country }, provider: dataProvider(rows) }
    }
  }
}

/**
 * A number of a bell curve centered on 0, always the same for a rank.
 *
 * @param rank Rank of the number.
 */
function bell(rank: number): number {
  const drawn = (step: number) => ((rank * step) % 1) + 1e-6
  return Math.sqrt(-2 * Math.log(drawn(0.618034))) * Math.cos(2 * Math.PI * drawn(0.754878))
}
