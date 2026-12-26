<!--
  List of the cells of a notebook, in its side panel
  (`docs/roadmaps/NOTEBOOK.md`, decision 29): the name of each cell, after
  the icon of its kind, then, for a SQL cell, its state: a dot of its color,
  with its number of rows; on the left, the arrows from a cell to those that
  read it: those of the cell under the pointer are lit, else those of the
  active cell. A click goes to the cell, and dragging its row moves it. The active
  one is lit.
-->
<script setup lang="ts">
import { shallowReactive, shallowRef } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { formatRowCount } from '@/api/querySession/labels'
import PanelHeader from '@/components/panel/PanelHeader.vue'

import { useCellDrag } from './cellDrag'
import type { NotebookLinks } from './cellLinks'
import { KIND_ICONS } from './cellKind'
import { STATE_TONES } from './cellState'
import NotebookLinkArcs from './NotebookLinkArcs.vue'
import type { NotebookRuns } from './notebookRuns'

const props = defineProps<{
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
  /**
   * The user moves a cell from its rank to the one where it is inserted.
   */
  move: [from: number, to: number]
}>()

/**
 * Id of the cell under the pointer, `null` for none.
 */
const hoveredId = shallowRef<number | null>(null)

/**
 * Rows of the cells, by id.
 */
const rows = shallowReactive(new Map<number, HTMLElement>())

/**
 * Drag of a cell by its row.
 */
const { dropAt, ...drag } = useCellDrag(
  () => props.cells,
  (cell) => rows.get(cell.id),
  (from, to) => emit('move', from, to),
)
</script>

<template>
  <panel-header :title="$t('panel.panel.cells')" />
  <p v-if="cells.length === 0" class="text-fg-secondary">{{ $t('notebook.no_cell') }}</p>
  <div
    v-else
    class="flex min-h-0 flex-1 overflow-y-auto"
    @dragenter="drag.over"
    @dragover="drag.over"
    @drop.prevent="drag.drop"
    @dragend="drag.end"
  >
    <notebook-link-arcs
      v-if="cells.some((cell) => links.reads(cell.id).length > 0)"
      :cells="cells"
      :links="links"
      :lit-id="hoveredId ?? activeId"
    />
    <ol class="flex min-w-0 flex-1 flex-col" @pointerleave="hoveredId = null">
      <li
        v-for="(cell, index) in cells"
        :key="cell.id"
        :ref="(row) => (row ? rows.set(cell.id, row as HTMLElement) : rows.delete(cell.id))"
        class="relative flex"
        draggable="true"
        @pointerenter="hoveredId = cell.id"
        @dragstart="drag.start($event, index)"
      >
        <span
          v-if="dropAt === index || (dropAt === cells.length && index === cells.length - 1)"
          class="drop-line"
          :class="dropAt === index ? 'top-0' : 'bottom-0'"
          aria-hidden="true"
        />
        <button
          type="button"
          class="flex h-8 min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-control px-3 text-start text-fg hover:bg-surface-raised aria-[current=true]:bg-primary/15 aria-[current=true]:text-fg-strong"
          :aria-current="cell.id === activeId"
          @click="emit('go', cell.id)"
        >
          <component
            :is="KIND_ICONS[cell.kind]"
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

<style scoped>
@reference "@/assets/main.css";

/* Where the cell being moved would go, as the insertion lines of the page. */
.drop-line {
  position: absolute;
  inset-inline: 0;
  border-block-start: var(--marker-width) solid var(--color-primary);
}
</style>
