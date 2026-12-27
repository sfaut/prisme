<!--
  Buttons of the result tab shown, or of the result of a cell of a notebook,
  right of the result tabs, side by side
  with the fold button of the results, as in the console's header:

  - Refresh: runs the query again in the tab; during the refresh, or while it
    waits for the running batch, it stops it. A query that only runs again
    from the editor (a write, a setting of the session, a statement that
    runs others) keeps the button, disabled, its tooltip saying why.
  - Table or chart, when the tab shows a grid: which one stands there; under
    the chart, a button opens or closes its settings beside it.
  - User filter, when the tab shows a grid: a funnel, as in the console,
    expands or collapses the filter's form. Collapsed, the filter stays
    applied; the button shows it in the primary color.
  - Export, when the tab shows a grid: its menu, given by the view of the
    tab (`ResultView.vue`), groups its choices by destination. In a file,
    the selection or the displayed result as CSV or as a CTE, or the full
    result; in the clipboard or in the editor, as a CTE, or the selection as
    an `IN` clause.
-->
<script setup lang="ts">
import {
  ChartColumn,
  Funnel,
  RefreshCw,
  RefreshCwOff,
  Share,
  SlidersHorizontal,
  Table2,
} from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { RefreshRefusal } from '@/api/generated/RefreshRefusal'
import type { ResultChart } from '@/api/generated/ResultChart'
import { type QueryTab } from '@/api/querySession/state'
import { type RefreshState, showsGrid } from '@/api/querySession/selectors'

import type { MenuGroup } from '@/components/ui/menuItem'
import UiButton from '@/components/ui/UiButton.vue'
import UiChoiceSwitch from '@/components/ui/UiChoiceSwitch.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import { vTooltip } from '@/components/ui/tooltip'

const { t } = useI18n()

const props = defineProps<{
  /**
   * Tab shown.
   */
  tab: QueryTab
  /**
   * Refresh of the tab: running, waiting, possible or not; absent for a cell
   * of a notebook, which runs again by its own button.
   */
  refresh?: RefreshState
  /**
   * Choices of the export menu, by destination, given by the view of the
   * tab; absent until that view is mounted.
   */
  exportGroups?: MenuGroup[]
  /**
   * Chart of the result, absent where none can take the place of the grid.
   */
  chart?: ResultChart
}>()

const emit = defineEmits<{
  /**
   * The user asks to run the query again.
   */
  refresh: []
  /**
   * The user stops the refresh, or cancels it while it waits.
   */
  'stop-refresh': []
  /**
   * The user expands or collapses the form of the user filter.
   */
  'toggle-filter': []
  /**
   * The user changes what stands for the result, or opens the settings of its
   * chart.
   */
  chart: [chart: ResultChart]
}>()

/**
 * What stands for the result.
 */
const view = computed({
  get: () => (props.chart?.shown ? 'chart' : 'table'),
  set: (chosen) => emit('chart', { ...props.chart!, shown: chosen === 'chart' }),
})

/**
 * Is a refresh running or waiting? Its button then stops it.
 */
const refreshing = computed(() => props.refresh === 'running' || props.refresh === 'queued')

/**
 * Why a query only runs again from the editor, by the refusal of its refresh.
 */
const REFUSALS: Record<RefreshRefusal, () => string> = {
  write: () => t('result.refusal.write'),
  session: () => t('result.refusal.session'),
  block: () => t('result.refusal.block'),
}

/**
 * Tooltip of the refresh button: what a click does, by the state of the
 * refresh, or why it is disabled.
 */
const refreshTooltip = computed(() => {
  switch (props.refresh) {
    case 'refused':
      return {
        title: t('result.refresh.unavailable'),
        description: props.tab.refreshRefusal === null ? '' : REFUSALS[props.tab.refreshRefusal](),
      }
    case 'running':
      return {
        title: t('result.refresh.stop'),
        description: t('result.refresh.stop_description'),
      }
    case 'queued':
      return {
        title: t('result.refresh.cancel'),
        description: t('result.refresh.cancel_description'),
      }
    default:
      return { title: t('result.refresh.title'), description: t('result.refresh.description') }
  }
})

/**
 * Label of the user filter button: what a click does, and whether the
 * filter keeps only some rows.
 */
const filterLabel = computed(() => {
  const label = props.tab.filterOpen
    ? t('result.filter_button.hide')
    : t('result.filter_button.show')
  return props.tab.filter.text === '' ? label : t('result.filter_button.with_active', { label })
})
</script>

<template>
  <template v-if="chart && showsGrid(tab)">
    <ui-choice-switch
      v-model="view"
      :label="$t('result.view.label')"
      :items="[
        { value: 'table', label: $t('result.view.table'), icon: Table2 },
        { value: 'chart', label: $t('result.view.chart'), icon: ChartColumn },
      ]"
    />
    <ui-button
      v-if="chart.shown"
      :icon="SlidersHorizontal"
      variant="ghost"
      :tone="chart.settings_open ? 'primary' : 'neutral'"
      small
      :aria-pressed="chart.settings_open"
      :aria-label="$t('chart.panel.title')"
      v-tooltip="$t('chart.panel.title')"
      @click="emit('chart', { ...chart, settings_open: !chart.settings_open })"
    />
  </template>
  <ui-button
    v-if="refresh"
    :icon="refreshing ? RefreshCwOff : RefreshCw"
    variant="ghost"
    :tone="refreshing ? 'primary' : 'neutral'"
    small
    :disabled="refresh === 'unavailable' || refresh === 'refused'"
    :aria-label="refreshing ? $t('result.refresh.stop') : $t('result.refresh.title')"
    v-tooltip="refreshTooltip"
    @click="refreshing ? emit('stop-refresh') : emit('refresh')"
  />
  <ui-button
    v-if="showsGrid(tab)"
    :icon="Funnel"
    variant="ghost"
    :tone="tab.filter.text === '' ? 'neutral' : 'primary'"
    small
    :class="{ 'bg-surface-raised': tab.filterOpen }"
    :aria-pressed="tab.filterOpen"
    :aria-label="filterLabel"
    v-tooltip="{
      title: tab.filterOpen ? $t('result.filter_button.hide') : $t('result.filter_button.show'),
      description: tab.filter.text === '' ? '' : $t('result.filter_button.active'),
    }"
    @click="emit('toggle-filter')"
  />
  <ui-dropdown-menu v-if="showsGrid(tab) && exportGroups" :groups="exportGroups">
    <ui-button
      :icon="Share"
      variant="ghost"
      small
      :aria-label="$t('result.export')"
      v-tooltip="$t('result.export')"
    />
  </ui-dropdown-menu>
</template>
