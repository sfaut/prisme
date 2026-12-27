<!--
  Body of a chart cell (`docs/roadmaps/ABSCISSE.md`, step 14): the chart of the
  result of another cell, whole, whatever the filter of its grid; it follows the
  runs of that cell. Its height is set by the bottom border, as that of a grid.
-->
<script setup lang="ts">
import { computed, defineAsyncComponent, useTemplateRef } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { showsGrid } from '@/api/querySession/selectors'
import { cellDisplay, useNotebookCellsStore } from '@/stores/notebookCells'
import { cssPixels } from '@/utils/cssLength'

import type { NotebookLinks } from './cellLinks'
import NotebookCellLinks from './NotebookCellLinks.vue'
import NotebookResizeLine from './NotebookResizeLine.vue'
import type { NotebookRuns } from './notebookRuns'

const ChartResult = defineAsyncComponent(() => import('@/components/chart/ChartResult.vue'))

/**
 * Smallest height set by hand, in CSS pixels, read once from the theme.
 */
const MIN_HEIGHT = cssPixels('--notebook-grid-min-height', 48)

const props = defineProps<{
  /**
   * Chart cell.
   */
  cell: NotebookCell
  /**
   * Cell it draws, `null` without one.
   */
  drawn: NotebookCell | null
  /**
   * Runs of the notebook.
   */
  runs: NotebookRuns
  /**
   * Links between the cells of the notebook.
   */
  links: NotebookLinks
}>()

const cells = useNotebookCellsStore()

const area = useTemplateRef<HTMLElement>('area')

const display = computed(() => cellDisplay(props.cell))

/**
 * Result drawn, `null` without one that has columns.
 */
const tab = computed(() => {
  const shown = props.drawn === null ? null : props.runs.shown(props.drawn.id)
  return shown !== null && showsGrid(shown) ? shown : null
})

/**
 * Height of the chart set by hand, if any.
 */
const areaStyle = computed(() => {
  const height = display.value.grid_height
  return height === null ? undefined : { blockSize: `${height}px` }
})
</script>

<template>
  <div class="flex flex-col border-t border-line">
    <div v-if="tab" ref="area" class="flex h-108" :style="areaStyle">
      <chart-result
        :key="drawn!.id"
        :tab="tab"
        :chart="display.chart"
        whole
        @change="(chart) => cells.changeDisplay(cell, { chart })"
      />
    </div>
    <p v-else class="px-3 py-3 text-fg-secondary" role="status">
      <template v-if="cell.text === ''">{{ $t('notebook.chart.none') }}</template>
      <template v-else-if="drawn === null">
        {{ $t('notebook.chart.missing', { name: cell.text }) }}
      </template>
      <template v-else>{{ $t('notebook.chart.no_result', { name: drawn.name }) }}</template>
    </p>
    <notebook-cell-links
      v-if="drawn"
      class="border-t border-line px-3 py-2"
      :cell-id="cell.id"
      :links="links"
    />
    <div
      v-if="area"
      class="absolute inset-x-(--radius-control) top-full group-data-active/cell:[--grip-color:var(--color-primary)]"
    >
      <notebook-resize-line
        on-border
        :label="$t('notebook.cell.grid_height', { name: cell.name })"
        :target="area"
        :min="MIN_HEIGHT"
        @resize="(height) => cells.changeDisplay(cell, { grid_height: height })"
      />
    </div>
  </div>
</template>
