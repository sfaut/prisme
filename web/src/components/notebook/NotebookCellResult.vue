<!--
  Result of a SQL cell, under its SQL (`docs/roadmaps/NOTEBOOK.md`, decisions
  21, 22 and 36): the error of its last run, whose cell keeps the former
  result, paler, with its date; then its grid, that of the editors
  (`ResultView.vue`), whose height the bottom border of the cell sets. Folded, a line says
  how many rows it has, and unfolds it.
-->
<script setup lang="ts">
import { Table } from '@lucide/vue'
import { computed, ref, shallowRef, useTemplateRef, watchEffect } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { Message } from '@/api/messages'
import { formatRowCount, outcomeSummary } from '@/api/querySession/labels'
import type { GridLayout, QueryTab } from '@/api/querySession/state'
import { gridDocument } from '@/components/result/gridDisplay'
import type { ResultServer } from '@/components/result/resultExports'
import ResultView from '@/components/result/ResultView.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import { cellDisplay, useNotebookCellsStore } from '@/stores/notebookCells'
import { useSettingsStore } from '@/stores/settings'
import { cssPixels } from '@/utils/cssLength'
import { formatInstant } from '@/utils/format'

import type { NotebookLinks } from './cellLinks'
import NotebookCellLinks from './NotebookCellLinks.vue'
import type { NotebookRuns } from './notebookRuns'
import NotebookResizeLine from './NotebookResizeLine.vue'

/**
 * Smallest height set by hand, in CSS pixels, read once from the theme.
 */
const MIN_HEIGHT = cssPixels('--notebook-grid-min-height', 48)

const props = defineProps<{
  /**
   * SQL cell.
   */
  cell: NotebookCell
  /**
   * Runs of the notebook.
   */
  runs: NotebookRuns
  /**
   * Links between the cells of the notebook.
   */
  links: NotebookLinks
  /**
   * Is it the last grid used, which the data explorer follows?
   */
  followed: boolean
  /**
   * Server of the cell, `null` while unknown.
   */
  server: ResultServer | null
}>()

const cells = useNotebookCellsStore()
const settings = useSettingsStore()

const view = useTemplateRef<InstanceType<typeof ResultView>>('view')

/**
 * What the runs of the cell left.
 */
const result = computed(() => props.runs.of(props.cell.id))

/**
 * Error hidden by the user: the state of the cell stays, and the error of
 * another run shows.
 */
const hidden = ref<Message | null>(null)

/**
 * Error shown above the result.
 */
const error = computed(() => (result.value.error === hidden.value ? null : result.value.error))

/**
 * Display of the cell.
 */
const display = computed(() => cellDisplay(props.cell))

/**
 * Result shown. A cell that folds keeps it until it is closed, although its
 * runs free it at once.
 */
const tab = shallowRef<QueryTab | null>(null)

watchEffect(() => {
  if (!display.value.folded) {
    tab.value = props.runs.shown(props.cell.id)
  }
})

/**
 * Is the result folded?
 */
const folded = computed(() => display.value.view === 'code')

/**
 * Line of a folded result: its number of rows, or what its statement did.
 */
const summary = computed(() => {
  const run = result.value.run
  if (run === null) {
    return null
  }
  if (run.columns.length > 0) {
    return { rows: formatRowCount(run.row_count, null) }
  }
  return run.report ? { done: outcomeSummary(run.report.verb, run.report.outcome) } : null
})

/**
 * Height of the grid: the one set by hand, else that of its rows, up to the
 * number of the preferences, under the header and above the scrollbar. A chart
 * has that of its own.
 */
const gridStyle = computed(() => {
  const height = display.value.grid_height
  if (height === null && display.value.chart.shown) {
    return undefined
  }
  return height === null
    ? {
        maxBlockSize: `calc(${settings.notebook.resultRows + 1} * var(--grid-row-height) + var(--scrollbar-height))`,
      }
    : { blockSize: `${height}px` }
})

/**
 * Element of the grid, whose height the bottom border of the cell sets.
 */
const grid = computed(() => view.value?.gridElement ?? null)

/**
 * Keeps the layout of the grid with the display of the cell.
 *
 * @param layout New layout, `null` for the default one.
 */
function keepLayout(layout: GridLayout | null): void {
  if (tab.value) {
    tab.value.grid = layout
    keepGrid()
  }
}

/**
 * Saves the display of the grid: its layout, its filter.
 */
function keepGrid(): void {
  if (tab.value) {
    cells.changeDisplay(props.cell, { grid: gridDocument(tab.value) })
  }
}

defineExpose({
  /**
   * Choices of the export menu, absent without a grid on screen.
   */
  exportGroups: computed(() => view.value?.exportGroups),
})
</script>

<template>
  <div class="flex flex-col">
    <!-- The former result stays under the error, with its date. -->
    <div v-if="error" class="flex flex-col bg-error/12">
      <ui-message tone="error" class="bg-transparent" :message="error" @close="hidden = error" />
      <p v-if="result.run" class="px-3 pb-3 text-sm text-error">
        {{ $t('notebook.cell.kept', { date: formatInstant(Date.parse(result.run.ended_at)) }) }}
      </p>
    </div>
    <div
      v-if="folded && !runs.busy(cell.id) && summary"
      class="flex min-h-8 items-center gap-4 px-3 py-2"
    >
      <button
        type="button"
        class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-start text-fg-secondary hover:text-fg-strong"
        @click="cells.changeDisplay(cell, { view: 'both' })"
      >
        <Table class="size-5 shrink-0" aria-hidden="true" />
        {{ summary.rows ? $t('notebook.cell.folded', { rows: summary.rows }) : summary.done }}
      </button>
      <notebook-cell-links :cell-id="cell.id" :links="links" />
    </div>
    <result-view
      v-else-if="tab && !folded"
      ref="view"
      :key="tab.id"
      v-model:filter="tab.filter"
      embedded
      :class="{ 'opacity-50': result.error !== null }"
      :tab="tab"
      :displayed="followed"
      :server="server"
      :indent-size="settings.settings?.indent_size ?? 2"
      :grid-style="gridStyle"
      :chart="display.chart"
      @chart="(chart) => cells.changeDisplay(cell, { chart })"
      @layout="keepLayout"
      @filtered="keepGrid"
    >
      <template #status>
        <notebook-cell-links :cell-id="cell.id" :links="links" />
      </template>
    </result-view>
    <p v-else-if="result.state === 'never' && !folded" class="px-3 py-3 text-fg-secondary">
      {{ $t('notebook.cell.never_run') }}
    </p>
    <!-- On the bottom border of the cell, the box it is placed in, between its
         rounded corners: away from the scrollbar of the grid. Its grip has the
         color of that border. -->
    <div
      v-if="grid"
      class="absolute inset-x-(--radius-control) top-full group-data-active/cell:[--grip-color:var(--color-primary)]"
    >
      <notebook-resize-line
        on-border
        :label="$t('notebook.cell.grid_height', { name: cell.name })"
        :target="grid"
        :min="MIN_HEIGHT"
        @resize="(height) => cells.changeDisplay(cell, { grid_height: height })"
      />
    </div>
  </div>
</template>
