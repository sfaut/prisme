<!--
  Chart of a result, in place of its grid (`docs/roadmaps/ABSCISSE.md`,
  decisions 2 and 21), with its settings beside it (`ChartPanel.vue`). What it
  draws is proposed after the types of the columns, then changed in the panel;
  it follows the rows as they come.

  The chart belongs to a result tab or to a cell of a notebook, which saves it:
  this component gives each change to its parent. The figures are computed only
  while the chart is on screen.
-->
<script setup lang="ts">
import type { ChartState, DrawnSeries } from 'abscisse'
import { computed, shallowRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ResultChart } from '@/api/generated/ResultChart'
import { shownResult } from '@/api/querySession/selectors'
import type { QueryTab } from '@/api/querySession/state'
import { useSettingsStore } from '@/stores/settings'
import { useOnScreen } from '@/utils/onScreen'

import ChartPanel from './ChartPanel.vue'
import ChartView from './ChartView.vue'
import { dataChoices } from './data/choices'
import { fieldsOf, isDated, isNumber } from './data/fields'
import { DateExtent } from './data/grouping'
import { drawnReferences } from './data/references'
import { chartSpec } from './data/spec'
import { useChartProvider } from './data/useChartProvider'
import type { ChartKind } from './settings/kinds'
import { type ChartValues, valueNamed } from './settings/values'

const props = defineProps<{
  /**
   * Result drawn.
   */
  tab: QueryTab
  /**
   * What is changed in the chart.
   */
  chart: ResultChart
  /**
   * Is the whole result drawn, whatever the filter of its grid keeps?
   */
  whole?: boolean
}>()

const emit = defineEmits<{
  /**
   * The chart, or its settings, changed: the document keeps it, and saves it.
   */
  change: [chart: ResultChart]
}>()

const { t } = useI18n()
const settings = useSettingsStore()

const root = useTemplateRef<HTMLElement>('root')
const onScreen = useOnScreen(root)

const result = computed(() => shownResult(props.tab))

/**
 * Columns of the result. The same list while the columns stay the same.
 */
const fields = computed(() =>
  fieldsOf(result.value?.columns ?? [], result.value?.columnTypes ?? []),
)

const provider = useChartProvider(
  () => props.tab,
  () => onScreen.value,
  () => fields.value,
  () => (props.whole ? null : props.tab.filter),
)

/**
 * Settings of the preferences, under those of the chart.
 */
const below = computed(() => settings.settings?.charts.values ?? {})
const palettes = computed(() => settings.settings?.charts.palettes ?? [])
const values = computed<ChartValues>(() => ({ ...below.value, ...props.chart.values }))

const kind = computed(() => valueNamed('kind', values.value) as ChartKind)
const choices = computed(() => dataChoices(kind.value, fields.value, props.chart.values))

/**
 * Column of dates that the chart groups, `undefined` for none.
 */
const dated = computed(() => {
  const { x, along } = choices.value
  const name = kind.value === 'ranks' ? along : x
  return fields.value.find((field) => field.name === name && isDated(field))
})

/**
 * Reader of the time that the rows cover, in the column of dates.
 */
const extent = computed(() =>
  dated.value === undefined || result.value === null
    ? null
    : new DateExtent(result.value.rows, fields.value.indexOf(dated.value)),
)

/**
 * Period proposed for the dates, read again with the rows of each drawing.
 */
const period = computed(() => {
  void provider.value
  return extent.value?.period(dated.value?.family === 'datetime') ?? 'none'
})

/**
 * What to draw, `null` when the result lacks a column.
 */
const spec = computed(() =>
  chartSpec(
    kind.value,
    choices.value,
    fields.value,
    values.value,
    period.value,
    t('chart.data.rows'),
  ),
)

/**
 * What the result lacks for this kind.
 */
const missing = computed(() => {
  if (kind.value === 'calendar') return t('chart.data.no_date')
  return kind.value === 'histogram' ? t('chart.data.no_number') : t('chart.data.no_target')
})

const numericX = computed(() =>
  fields.value.some((field) => field.name === choices.value.x && isNumber(field)),
)

const currency = computed(() =>
  valueNamed('format', values.value) === 'money'
    ? String(valueNamed('currency', values.value))
    : undefined,
)

const references = computed(() =>
  drawnReferences(
    props.chart.references,
    numericX.value ? 'number' : dated.value === undefined ? 'text' : 'date',
  ),
)

/**
 * Series drawn last, whose colors and order the panel offers.
 */
const series = shallowRef<DrawnSeries[]>([])

/**
 * Keeps the series of a drawing: a chart in error keeps those it had, so that
 * the panel does not jump while a setting is changed.
 *
 * @param state State of the chart.
 */
function follow(state: ChartState): void {
  if (state.state === 'drawn') {
    series.value = state.series
  }
}
</script>

<template>
  <div ref="root" class="flex min-h-0 min-w-0 flex-1">
    <div class="flex min-h-0 min-w-0 flex-1 overflow-auto p-3">
      <p v-if="spec === null" role="status" class="m-auto text-center text-fg-secondary">
        {{ missing }}
      </p>
      <chart-view
        v-else-if="provider"
        :kind
        :spec
        :provider
        :values
        :palettes
        :currency
        :colors="chart.colors"
        :references
        class="min-h-0 min-w-0 flex-1"
        @state="follow"
      />
      <p v-else role="status" class="m-auto text-center text-fg-secondary">
        {{ $t('chart.message.reading') }}
      </p>
    </div>
    <chart-panel
      v-if="chart.settings_open"
      :model-value="chart"
      :kind
      :fields
      :choices
      :period
      :below
      :palettes
      :series
      :numeric-x="numericX"
      @update:model-value="emit('change', $event)"
    />
  </div>
</template>
