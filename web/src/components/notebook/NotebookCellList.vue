<!--
  List of the cells of a notebook, in its side panel
  (`docs/roadmaps/NOTEBOOK.md`, decision 29): the name of each cell, after
  the icon of its kind, then, for a SQL cell, its state: a dot of its color,
  with its number of rows; on the left, the arrows from a cell to those that
  read it. A click goes to the cell. The active one is lit.
-->
<script setup lang="ts">
import { CodeXml, Database, Pilcrow } from '@lucide/vue'
import type { Component } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { formatRowCount } from '@/api/querySession/labels'
import PanelHeader from '@/components/panel/PanelHeader.vue'

import type { NotebookLinks } from './cellLinks'
import { STATE_TONES } from './cellState'
import NotebookLinkArcs from './NotebookLinkArcs.vue'
import type { NotebookRuns } from './notebookRuns'

defineProps<{
  /**
   * Cells of the notebook, from the first to the last.
   */
  cells: NotebookCell[]
  /**
   * Id of the active cell, `null` for none.
   */
  activeId: number | null
  /**
   * Runs of the notebook.
   */
  runs: NotebookRuns
  /**
   * Links between the cells.
   */
  links: NotebookLinks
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
  <div v-else class="flex min-h-0 flex-1 overflow-y-auto">
    <notebook-link-arcs
      v-if="cells.some((cell) => links.reads(cell.id).length > 0)"
      :cells="cells"
      :links="links"
      :active-id="activeId"
    />
    <ol class="flex min-w-0 flex-1 flex-col">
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
          <template v-if="cell.kind === 'sql'">
            <span v-if="runs.of(cell.id).run?.columns.length" class="text-sm text-fg-secondary">
              {{ formatRowCount(runs.of(cell.id).run!.row_count, null) }}
            </span>
            <span
              class="size-2 shrink-0 rounded-full"
              :class="STATE_TONES[links.stateOf(cell)].dot"
            />
          </template>
        </button>
      </li>
    </ol>
  </div>
</template>
