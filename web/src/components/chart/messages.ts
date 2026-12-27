/**
 * Messages of Abscisse in the language shown: it gives a code and values, the interface writes the
 * text. A code left out says a mistake of the application, never of the reader: its text in English,
 * written by the library, then helps the one who looks into it.
 */

import type { ChartInput, MessageCode } from 'abscisse'

import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Values of a message, its numbers written.
 */
type Values = Record<string, string>

/**
 * Text of each message.
 */
const MESSAGES: Partial<Record<MessageCode, (values: Values) => string>> = {
  waiting: () => t('chart.message.waiting'),
  empty: () => t('chart.message.empty'),
  total: () => t('chart.message.total'),
  others: (values) => t('chart.message.others', values),
  'sankey-received': () => t('chart.message.sankey_received'),
  'sankey-sent': () => t('chart.message.sankey_sent'),
  'ranking-more': (values) => t('chart.message.ranking_more', values),
  'ranking-difference': () => t('chart.message.ranking_difference'),
  'share-of': (values) => t('chart.message.share_of', values),
  'share-of-total': () => t('chart.message.share_of_total'),
  'line-summary': (values) => t('chart.message.line_summary', values),
  'bar-summary': (values) => t('chart.message.bar_summary', values),
  'histogram-summary': (values) => t('chart.message.histogram_summary', values),
  'radar-summary': (values) => t('chart.message.radar_summary', values),
  'funnel-summary': (values) => t('chart.message.funnel_summary', values),
  'sankey-summary': (values) => t('chart.message.sankey_summary', values),
  'pie-summary': (values) => t('chart.message.pie_summary', values),
  'ranking-podium-summary': (values) => t('chart.message.ranking_podium_summary', values),
  'ranking-summary': (values) => t('chart.message.ranking_summary', values),
  'date-missing': (values) => t('chart.message.date_missing', values),
  'number-missing': (values) => t('chart.message.number_missing', values),
  'value-missing': (values) => t('chart.message.value_missing', values),
  'sankey-end-missing': (values) => t('chart.message.sankey_end_missing', values),
  'bins-beyond-bounds': (values) => t('chart.message.bins_beyond_bounds', values),
  'periods-not-filled': () => t('chart.message.periods_not_filled'),
  'dates-together': (values) => t('chart.message.dates_together', values),
  'periods-partial': (values) => t('chart.message.periods_partial', values),
  'axes-beyond-bounds': (values) => t('chart.message.axes_beyond_bounds', values),
  'log-left-out': (values) => t('chart.message.log_left_out', values),
  'reference-beyond-bounds': (values) => t('chart.message.reference_beyond_bounds', values),
  crowded: (values) => t('chart.message.crowded', values),
  'pie-many-levels': (values) => t('chart.message.pie_many_levels', values),
  'pie-not-additive': () => t('chart.message.pie_not_additive'),
  reduced: (values) => t('chart.message.reduced', values),
  'point-twice': (values) => t('chart.message.point_twice', values),
  'share-negative': (values) => t('chart.message.share_negative', values),
  'log-and-stack': () => t('chart.message.log_and_stack'),
  'radar-few': (values) => t('chart.message.radar_few', values),
  'funnel-negative': (values) => t('chart.message.funnel_negative', values),
  'pie-negative': (values) => t('chart.message.pie_negative', values),
  'sankey-negative': (values) => t('chart.message.sankey_negative', values),
  'sankey-too-many': (values) => t('chart.message.sankey_too_many', values),
  'sankey-loop': (values) => t('chart.message.sankey_loop', values),
  'value-number': (values) => t('chart.message.value_number', values),
  'value-date': (values) => t('chart.message.value_date', values),
  'column-unknown': (values) => t('chart.message.column_unknown', values),
  'gauge-needle': (values) => t('chart.message.gauge_needle', values),
  'gauge-bounds': (values) => t('chart.message.gauge_bounds', values),
  'unit-negative': (values) => t('chart.message.unit_negative', values),
  'unit-too-many': (values) => t('chart.message.unit_too_many', values),
  'unit-whole': (values) => t('chart.message.unit_whole', values),
  'shape-path': (values) => t('chart.message.shape_path', values),
  'heatmap-calendar-days': () => t('chart.message.heatmap_calendar_days'),
  'gauge-summary': (values) => t('chart.message.gauge_summary', values),
  'unit-summary': (values) => t('chart.message.unit_summary', values),
  'heatmap-summary': (values) => t('chart.message.heatmap_summary', values),
  'unit-rest': () => t('chart.message.unit_rest'),
  'gauge-target': () => t('chart.message.gauge_target'),
  'unit-one-mark': (values) => t('chart.message.unit_one_mark', values),
  'heatmap-no-data': () => t('chart.message.heatmap_no_data'),
  'gauge-beyond-bounds': (values) => t('chart.message.gauge_beyond_bounds', values),
  'heatmap-beyond-bounds': (values) => t('chart.message.heatmap_beyond_bounds', values),
  'read-failed': (values) => t('chart.message.read_failed', values),
}

/**
 * Writes a message of a chart; `undefined` for one left to the library.
 *
 * @param message Message: its code and its values.
 */
export const describeChart: NonNullable<ChartInput['describe']> = ({ code, values }) => {
  const number = new Intl.NumberFormat(i18n.global.locale.value)
  const written = Object.entries(values).map(([name, value]) => [
    name,
    typeof value === 'number' ? number.format(value) : value,
  ])
  return MESSAGES[code as MessageCode]?.(Object.fromEntries(written))
}
