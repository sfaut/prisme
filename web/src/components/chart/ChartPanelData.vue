<!--
  What a chart draws of its result: the column of each place, the grouping of
  the dates and the computation (`data/choices.ts`). Only what differs from the
  proposal is kept in the chart.
-->
<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ChartValue } from '@/api/generated/ChartValue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

import ChartFieldList from './ChartFieldList.vue'
import ChartPanelRow from './ChartPanelRow.vue'
import {
  COMPUTES,
  type DataChoices,
  dataChoices,
  groupsDates,
  hasSeries,
  hasSeveralFigures,
  hasX,
  hasYears,
  xFields,
  yFields,
} from './data/choices'
import { type Field, isDated, NONE, YEARS } from './data/fields'
import { type Grouping, groupingsFor, isPart } from './data/grouping'
import { ROWS } from './pivotSource'
import type { ChartKind } from './settings/kinds'
import type { ChartValues } from './settings/values'

const props = defineProps<{
  /**
   * Kind of the chart.
   */
  kind: ChartKind
  /**
   * Columns of the result.
   */
  fields: Field[]
  /**
   * What the chart draws.
   */
  choices: DataChoices
  /**
   * Period proposed for the dates.
   */
  period: Grouping
}>()

/**
 * Values changed in the chart.
 */
const model = defineModel<ChartValues>({ required: true })

const { t } = useI18n()
const id = useId()

/**
 * Most figures and most levels, more than a chart can show.
 */
const MOST_FIGURES = 8
const MOST_LEVELS = 4

/**
 * Largest number of periods in a slice.
 */
const MOST_PERIODS = 1000

/**
 * Columns as choices of a list.
 *
 * @param fields Columns.
 */
const itemsOf = (fields: Field[]) => fields.map(({ name }) => ({ value: name, label: name }))

/**
 * Changes a choice. The one proposed anyway is not kept.
 *
 * @param name Name of the choice.
 * @param value New value; `undefined` gives the proposal back.
 */
function change(name: keyof DataChoices, value: ChartValue | undefined): void {
  const others = { ...model.value }
  delete others[name]
  const proposed = dataChoices(props.kind, props.fields, others)[name]
  const same = value === undefined || JSON.stringify(value) === JSON.stringify(proposed)
  model.value = same ? others : { ...others, [name]: value }
}

/**
 * Name of the place of X, after what the kind makes of it.
 */
const xLabel = computed(() => {
  switch (props.kind) {
    case 'pie':
    case 'donut':
      return t('chart.data.slices')
    case 'sankey':
      return t('chart.data.source')
    case 'ranking':
      return t('chart.data.ranked')
    case 'funnel':
      return t('chart.data.steps')
    case 'radial':
      return t('chart.data.rings')
    case 'unit':
    case 'waffle':
      return props.choices.series === NONE ? t('chart.data.parts') : t('chart.data.drawings')
    case 'heatmap':
      return t('chart.data.columns')
    case 'calendar':
      return t('chart.data.days')
    case 'radar':
      return t('chart.data.spokes')
    case 'histogram':
      return t('chart.data.bins')
    default:
      return t('chart.data.x')
  }
})

const free = computed(() => props.fields.filter(({ name }) => name !== props.choices.x))

const xItems = computed(() => itemsOf(xFields(props.kind, props.fields)))

const yItems = computed(() => [
  ...itemsOf(yFields(props.fields, props.choices.compute)),
  ...(props.choices.compute === NONE ? [] : [{ value: ROWS, label: t('chart.data.rows') }]),
])

const none = computed(() => ({ value: NONE, label: t('chart.data.none') }))

/**
 * Name of the figures: an axis, or a value where the kind has none.
 */
const yLabel = computed(() =>
  ['line', 'bar', 'histogram'].includes(props.kind) ? t('chart.data.y') : t('chart.data.figure'),
)

/**
 * Are the rows alone counted? No computation is then to be chosen.
 */
const onlyRows = computed(() => props.choices.y.every((name) => name === ROWS))

const alongItems = computed(() => [none.value, ...itemsOf(free.value)])

const seriesItems = computed(() => [
  ...(props.kind === 'sankey' ? [] : [none.value]),
  ...(hasYears(props.kind) && isPart(props.choices.grouping)
    ? [{ value: YEARS, label: t('chart.data.years') }]
    : []),
  ...itemsOf(free.value),
])

/**
 * Name of the series: the target of the flows, the rows of a heatmap, the parts of units, which
 * then have a drawing per value of X.
 */
const seriesLabel = computed(() => {
  switch (props.kind) {
    case 'sankey':
      return t('chart.data.target')
    case 'heatmap':
      return t('chart.data.lines')
    case 'unit':
    case 'waffle':
      return t('chart.data.parts_of_each')
    default:
      return t('chart.data.series')
  }
})

const computeItems = computed(() => {
  const labels = {
    sum: t('chart.data.sum'),
    avg: t('chart.data.avg'),
    count: t('chart.data.count'),
    min: t('chart.data.min'),
    max: t('chart.data.max'),
    [NONE]: t('chart.data.as_is'),
  }
  return COMPUTES.map((value) => ({ value, label: labels[value] }))
})

/**
 * Column of dates that the chart groups, `undefined` for none.
 */
const dated = computed(() => {
  const name = props.kind === 'ranking' ? props.choices.along : props.choices.x
  return props.choices.compute === NONE || !groupsDates(props.kind)
    ? undefined
    : props.fields.find((field) => field.name === name && isDated(field))
})

const GROUPINGS: Record<Grouping, () => string> = {
  decade: () => t('chart.period.decade'),
  year: () => t('chart.period.year'),
  'half-year': () => t('chart.period.half_year'),
  quarter: () => t('chart.period.quarter'),
  month: () => t('chart.period.month'),
  week: () => t('chart.period.week'),
  day: () => t('chart.period.day'),
  hour: () => t('chart.period.hour'),
  minute: () => t('chart.period.minute'),
  second: () => t('chart.period.second'),
  'part:quarter': () => t('chart.part.quarter'),
  'part:month': () => t('chart.part.month'),
  'part:week': () => t('chart.part.week'),
  'part:day-of-month': () => t('chart.part.day_of_month'),
  'part:day-of-week': () => t('chart.part.day_of_week'),
  'part:hour': () => t('chart.part.hour'),
  none: () => t('chart.data.as_is'),
}

const groupingItems = computed(() => [
  { value: 'auto', label: t('chart.period.auto', { period: GROUPINGS[props.period]() }) },
  ...groupingsFor(dated.value?.family === 'datetime').map((value) => ({
    value,
    label: GROUPINGS[value](),
  })),
])

/**
 * Is a slice made of several periods? Not for the parts of a date, nor for a
 * period that nobody chose.
 */
const sliced = computed(() => {
  const { grouping } = props.choices
  return dated.value !== undefined && !isPart(grouping) && !['auto', 'none'].includes(grouping)
})
</script>

<template>
  <chart-panel-row
    v-if="hasX(kind)"
    :label="xLabel"
    :for="`${id}-x`"
    :changed="'x' in model"
    @undo="change('x', undefined)"
  >
    <ui-select
      :id="`${id}-x`"
      :model-value="choices.x ?? undefined"
      :items="xItems"
      :label="xLabel"
      class="w-full"
      @update:model-value="change('x', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="kind === 'ranking'"
    :label="$t('chart.data.along')"
    :for="`${id}-along`"
    :changed="'along' in model"
    @undo="change('along', undefined)"
  >
    <ui-select
      :id="`${id}-along`"
      :model-value="choices.along"
      :items="alongItems"
      :label="$t('chart.data.along')"
      class="w-full"
      @update:model-value="change('along', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="dated"
    :label="$t('chart.data.grouping')"
    :for="`${id}-grouping`"
    :changed="'grouping' in model"
    stacked
    @undo="change('grouping', undefined)"
  >
    <ui-select
      :id="`${id}-grouping`"
      :model-value="choices.grouping"
      :items="groupingItems"
      :label="$t('chart.data.grouping')"
      class="w-full"
      @update:model-value="change('grouping', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="sliced"
    :label="$t('chart.data.every')"
    :for="`${id}-every`"
    :changed="'every' in model"
    @undo="change('every', undefined)"
  >
    <ui-input
      :id="`${id}-every`"
      :model-value="choices.every"
      type="number"
      min="1"
      :max="MOST_PERIODS"
      class="w-full"
      @update:model-value="change('every', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    :label="yLabel"
    :changed="'y' in model"
    :stacked="hasSeveralFigures(kind)"
    @undo="change('y', undefined)"
  >
    <chart-field-list
      :model-value="choices.y"
      :items="yItems"
      :label="yLabel"
      :add="$t('chart.data.add_figure')"
      :least="1"
      :most="hasSeveralFigures(kind) ? MOST_FIGURES : 1"
      @update:model-value="change('y', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="!onlyRows"
    :label="$t('chart.data.compute')"
    :for="`${id}-compute`"
    :changed="'compute' in model"
    @undo="change('compute', undefined)"
  >
    <ui-select
      :id="`${id}-compute`"
      :model-value="choices.compute"
      :items="computeItems"
      :label="$t('chart.data.compute')"
      class="w-full"
      @update:model-value="change('compute', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="hasSeries(kind)"
    :label="seriesLabel"
    :for="`${id}-series`"
    :changed="'series' in model"
    @undo="change('series', undefined)"
  >
    <ui-select
      :id="`${id}-series`"
      :model-value="choices.series"
      :items="seriesItems"
      :label="seriesLabel"
      class="w-full"
      @update:model-value="change('series', $event)"
    />
  </chart-panel-row>
  <chart-panel-row
    v-if="kind === 'pie' || kind === 'donut'"
    :label="$t('chart.data.levels')"
    :changed="'levels' in model"
    stacked
    @undo="change('levels', undefined)"
  >
    <chart-field-list
      :model-value="choices.levels"
      :items="itemsOf(free)"
      :label="$t('chart.data.levels')"
      :add="$t('chart.data.add_level')"
      :least="0"
      :most="MOST_LEVELS"
      @update:model-value="change('levels', $event)"
    />
  </chart-panel-row>
</template>
