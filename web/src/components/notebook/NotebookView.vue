<!--
  Tab of a notebook: its activity bar on its left edge, then the list of its
  cells, in a side panel sized as the object navigator, and its page
  (`NotebookPage.vue`). The catalog of the source of the active cell is read
  when the cell becomes active: opening a notebook connects to nothing.
-->
<script setup lang="ts">
import { computed, useTemplateRef, watch } from 'vue'

import SplitGroup from '@/components/split/SplitGroup.vue'
import SplitHandle from '@/components/split/SplitHandle.vue'
import SplitPanel from '@/components/split/SplitPanel.vue'
import { useCatalogStore } from '@/stores/catalog'
import { useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'

import NotebookActivityBar from './NotebookActivityBar.vue'
import NotebookCellList from './NotebookCellList.vue'
import NotebookPage from './NotebookPage.vue'

const props = defineProps<{
  /**
   * Notebook shown.
   */
  notebook: NotebookEntry
  /**
   * Is the notebook the active document, on screen?
   */
  active: boolean
}>()

const notebooks = useNotebooksStore()
const store = useNotebookCellsStore()
const catalog = useCatalogStore()

const page = useTemplateRef<InstanceType<typeof NotebookPage>>('page')

/**
 * Display of the notebook.
 */
const display = computed(() => notebooks.displayOf(props.notebook))

/**
 * Cells of the notebook, none before they are read.
 */
const cells = computed(() => store.cells[props.notebook.id] ?? [])

/**
 * Connection of the active cell, `null` without one.
 */
const activeConnection = computed(() => {
  const source = cells.value.find((cell) => cell.id === display.value.active_cell)?.source
  return props.active && source?.kind === 'connection' ? source.connection_id : null
})

watch(activeConnection, (connectionId) => {
  if (connectionId !== null) {
    // Without a catalog, the completion offers no name; the run will say
    // why the source does not answer.
    catalog.load(connectionId).catch(() => {})
  }
})
</script>

<template>
  <notebook-activity-bar :notebook="notebook" :active="active" />
  <split-group direction="horizontal" class="min-w-0 flex-1">
    <split-panel
      :id="`cells-panel-${notebook.id}`"
      :size="display.cells.size"
      :folded="!display.cells.open"
      default-size="var(--side-panel-width)"
      min-size="var(--side-panel-min-width)"
      folded-size="0px"
      class="flex"
      @update:size="
        (size: number | null) =>
          notebooks.changeDisplay(notebook, { cells: { ...display.cells, size } })
      "
      @update:folded="
        (folded: boolean) =>
          notebooks.changeDisplay(notebook, { cells: { ...display.cells, open: !folded } })
      "
    >
      <aside v-if="display.cells.open" class="flex min-w-0 flex-1 flex-col gap-4 px-4 pt-3 pb-4">
        <notebook-cell-list
          :cells="cells"
          :active-id="display.active_cell"
          @go="(cellId) => page?.go(cellId)"
        />
      </aside>
    </split-panel>
    <split-handle
      v-if="display.cells.open"
      :controls="`cells-panel-${notebook.id}`"
      :tooltip="{ title: $t('notebook.resize_cells') }"
    />
    <split-panel
      :id="`page-panel-${notebook.id}`"
      fill
      min-size="var(--editors-min-width)"
      class="flex"
    >
      <notebook-page ref="page" :notebook="notebook" :active="active" />
    </split-panel>
  </split-group>
</template>
