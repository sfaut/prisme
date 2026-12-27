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
  waiting: () => t('chart.message.reading'),
  empty: () => t('chart.message.empty'),
  total: () => t('chart.message.total'),
  others: (values) => t('chart.message.others', values),
  received: () => t('chart.message.received'),
  sent: () => t('chart.message.sent'),
  'ranks-more': (values) => t('chart.message.ranks_more', values),
  'gap-with-first': () => t('chart.message.gap_with_first'),
  'share-of': (values) => t('chart.message.share_of', values),
  'share-of-total': () => t('chart.message.share_of_total'),
  'summary-lines': (values) => t('chart.message.summary_lines', values),
  'summary-bars': (values) => t('chart.message.summary_bars', values),
  'summary-histogram': (values) => t('chart.message.summary_histogram', values),
  'summary-radar': (values) => t('chart.message.summary_radar', values),
  'summary-funnel': (values) => t('chart.message.summary_funnel', values),
  'summary-flows': (values) => t('chart.message.summary_flows', values),
  'summary-pie': (values) => t('chart.message.summary_pie', values),
  'summary-podium': (values) => t('chart.message.summary_podium', values),
  'summary-ranks': (values) => t('chart.message.summary_ranks', values),
  'without-date': (values) => t('chart.message.without_date', values),
  'without-number': (values) => t('chart.message.without_number', values),
  'without-value': (values) => t('chart.message.without_value', values),
  'without-end': (values) => t('chart.message.without_end', values),
  'beyond-classes': (values) => t('chart.message.beyond_classes', values),
  'periods-not-filled': () => t('chart.message.periods_not_filled'),
  'dates-together': (values) => t('chart.message.dates_together', values),
  'slices-partial': (values) => t('chart.message.slices_partial', values),
  'out-of-bounds': (values) => t('chart.message.out_of_bounds', values),
  'log-left-out': (values) => t('chart.message.log_left_out', values),
  'reference-outside': (values) => t('chart.message.reference_outside', values),
  crowded: (values) => t('chart.message.crowded', values),
  'many-levels': (values) => t('chart.message.many_levels', values),
  'not-additive': () => t('chart.message.not_additive'),
  reduced: (values) => t('chart.message.reduced', values),
  'point-twice': (values) => t('chart.message.point_twice', values),
  'share-negative': (values) => t('chart.message.share_negative', values),
  'log-and-stack': () => t('chart.message.log_and_stack'),
  'radar-few': (values) => t('chart.message.radar_few', values),
  'funnel-negative': (values) => t('chart.message.funnel_negative', values),
  'pie-negative': (values) => t('chart.message.pie_negative', values),
  'flow-negative': (values) => t('chart.message.flow_negative', values),
  'flow-many': (values) => t('chart.message.flow_many', values),
  'flow-loop': (values) => t('chart.message.flow_loop', values),
  'value-number': (values) => t('chart.message.value_number', values),
  'value-date': (values) => t('chart.message.value_date', values),
  'column-unknown': (values) => t('chart.message.column_unknown', values),
  'gauge-needle': (values) => t('chart.message.gauge_needle', values),
  'gauge-bounds': (values) => t('chart.message.gauge_bounds', values),
  'units-negative': (values) => t('chart.message.units_negative', values),
  'units-many': (values) => t('chart.message.units_many', values),
  'units-whole': (values) => t('chart.message.units_whole', values),
  'outline-path': (values) => t('chart.message.outline_path', values),
  'calendar-days': () => t('chart.message.calendar_days'),
  'summary-gauge': (values) => t('chart.message.summary_gauge', values),
  'summary-units': (values) => t('chart.message.summary_units', values),
  'summary-heatmap': (values) => t('chart.message.summary_heatmap', values),
  rest: () => t('chart.message.rest'),
  target: () => t('chart.message.target'),
  'one-mark': (values) => t('chart.message.one_mark', values),
  'without-data': () => t('chart.message.without_data'),
  'dial-bounds': (values) => t('chart.message.dial_bounds', values),
  'color-bounds': (values) => t('chart.message.color_bounds', values),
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
