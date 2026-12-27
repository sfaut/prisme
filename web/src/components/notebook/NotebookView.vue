<!--
  Tab of a notebook: its activity bar on its left edge, then the list of its
  cells, in a side panel sized as the object navigator, its page
  (`NotebookPage.vue`), and the data explorer of its grids on the right, as in
  an editor. It holds the runs of the cells (`notebookRuns.ts`), read once the
  cells are, and the links between them (`cellLinks.ts`), and tells the
  document the progress of the runs and an open transaction. The catalog of the
  source of the active cell is read when the cell becomes active: opening a
  notebook connects to nothing.
-->
<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, provide, ref, useTemplateRef, watch } from 'vue'

import { errorMessage } from '@/api/errorMessage'
import type { Message } from '@/api/messages'
import type { BatchProgress } from '@/api/querySession/selectors'
import { DOCUMENT_EXPLORER } from '@/components/explorer/documentExplorer'
import SplitGroup from '@/components/split/SplitGroup.vue'
import SplitHandle from '@/components/split/SplitHandle.vue'
import SplitPanel from '@/components/split/SplitPanel.vue'
import { useCatalogStore } from '@/stores/catalog'
import { useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'

import NotebookActivityBar from './NotebookActivityBar.vue'
import NotebookCellList from './NotebookCellList.vue'
import NotebookPage from './NotebookPage.vue'
import { useCellLinks } from './cellLinks'
import { useNotebookRuns } from './notebookRuns'

// Loaded with the first opening of the panel.
const ExplorerPanel = defineAsyncComponent(() => import('@/components/explorer/ExplorerPanel.vue'))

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

const emit = defineEmits<{
  /**
   * The progress of the cells run changed.
   */
  progress: [progress: BatchProgress | null]
  /**
   * A transaction opened on a session of the notebook, or none is left.
   */
  transaction: [open: boolean]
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

/**
 * Runs of the cells.
 */
const runs = useNotebookRuns(
  props.notebook.id,
  () => cells.value,
  () => display.value.active_cell,
)

/**
 * Links between the cells.
 */
const links = useCellLinks(props.notebook.id, () => cells.value, runs.of)

provide(DOCUMENT_EXPLORER, {
  documentId: props.notebook.id,
  open: () => display.value.explorer.open,
})

/**
 * Why the cells could not be read, `null` without a failure.
 */
const failure = ref<Message | null>(null)

onMounted(async () => {
  try {
    await store.load(props.notebook.id)
  } catch (error) {
    failure.value = errorMessage(error)
    return
  }
  await runs.readRuns()
})

watch(runs.progress, (progress) => emit('progress', progress))

watch(
  () => runs.transactions.value.length > 0,
  (open) => emit('transaction', open),
)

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
          :runs="runs"
          :links="links"
          @go="(cellId) => page?.go(cellId)"
          @move="(from, to) => store.move(notebook.id, from, to)"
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
      <notebook-page
        ref="page"
        v-model:failure="failure"
        :notebook="notebook"
        :active="active"
        :runs="runs"
        :links="links"
      />
    </split-panel>
    <split-handle
      v-if="display.explorer.open"
      :controls="`explorer-panel-${notebook.id}`"
      :tooltip="{
        title: $t('app.resize.explorer.title'),
        description: $t('app.resize.explorer.description'),
      }"
    />
    <split-panel
      :id="`explorer-panel-${notebook.id}`"
      :size="display.explorer.size"
      :folded="!display.explorer.open"
      default-size="var(--side-panel-width)"
      min-size="var(--side-panel-min-width)"
      folded-size="0px"
      class="flex"
      @update:size="
        (size: number | null) =>
          notebooks.changeDisplay(notebook, { explorer: { ...display.explorer, size } })
      "
      @update:folded="
        (folded: boolean) =>
          notebooks.changeDisplay(notebook, { explorer: { ...display.explorer, open: !folded } })
      "
    >
      <aside v-if="display.explorer.open" class="flex min-w-0 flex-1 flex-col px-4 pt-3 pb-4">
        <explorer-panel :document-id="notebook.id" />
      </aside>
    </split-panel>
  </split-group>
</template>
