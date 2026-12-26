<!--
  List of the cells of a notebook, in its side panel
  (`docs/roadmaps/NOTEBOOK.md`, decision 29): the name of each cell, after
  the icon of its kind; a click goes to the cell. The active one is lit.
-->
<script setup lang="ts">
import { CodeXml, Database, Pilcrow } from '@lucide/vue'
import type { Component } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import PanelHeader from '@/components/panel/PanelHeader.vue'

defineProps<{
  /**
   * Cells of the notebook, from the first to the last.
   */
  cells: NotebookCell[]
  /**
   * Id of the active cell, `null` for none.
   */
  activeId: number | null
}>()

const emit = defineEmits<{
  /**
   * The user goes to a cell.
   */
  go: [cellId: number]
}>()

/**
 * Icon of each kind of cell.
 */
const ICONS: Record<CellKind, Component> = {
  sql: Database,
  markdown: Pilcrow,
  html: CodeXml,
}
</script>

<template>
  <panel-header :title="$t('panel.panel.cells')" />
  <p v-if="cells.length === 0" class="text-fg-secondary">{{ $t('notebook.no_cell') }}</p>
  <ol v-else class="flex min-h-0 flex-1 flex-col overflow-y-auto">
    <li v-for="cell in cells" :key="cell.id" class="flex">
      <button
        type="button"
        class="flex h-8 min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-control px-3 text-start text-fg hover:bg-surface-raised aria-[current=true]:bg-primary/15 aria-[current=true]:text-fg-strong"
        :aria-current="cell.id === activeId"
        @click="emit('go', cell.id)"
      >
        <component
          :is="ICONS[cell.kind]"
          class="size-5 shrink-0 text-fg-secondary"
          aria-hidden="true"
        />
        <span class="min-w-0 flex-1 truncate font-mono text-trim">{{ cell.name }}</span>
      </button>
    </li>
  </ol>
</template>
