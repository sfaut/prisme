/**
 * Save of the chart of a result tab, shortly after its last change: a title is typed letter by
 * letter.
 */

import { updateResultChart } from '@/api/editors'
import type { ResultChart } from '@/api/generated/ResultChart'
import type { QueryTab } from '@/api/querySession/state'
import { deferredSave } from '@/utils/deferredSave'

const saves = deferredSave<QueryTab>((tab, keepalive) =>
  updateResultChart(tab.id, tab.chart, { keepalive }),
)

/**
 * Keeps the chart of a tab, and saves it.
 *
 * @param tab Result tab.
 * @param chart Its chart.
 */
export function keepChart(tab: QueryTab, chart: ResultChart): void {
  tab.chart = chart
  saves.schedule(tab)
}
