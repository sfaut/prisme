<!--
  List of the cells of a notebook, in its side panel
  (`docs/roadmaps/NOTEBOOK.md`, decision 29): the name of each cell. A SQL
  cell has before it the dot of its state, under it its number of rows, or its
  state when there is more to say, and the badge of its engine at the end of
  the row; a text cell, the icon and the name of its language. On the left, the arrows from a cell to those that
  read it: those of the cell under the pointer are lit, else those of the
  active cell. A click goes to the cell, and dragging its row moves it. The active
  one is lit.
-->
<script setup lang="ts">
import { shallowReactive, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Flavor } from '@/api/generated/Flavor'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { formatRowCount, outcomeSummary } from '@/api/querySession/labels'
import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import PanelHeader from '@/components/panel/PanelHeader.vue'
import { useConnectionsStore } from '@/stores/connections'

import { useCellDrag } from './cellDrag'
import type { NotebookLinks } from './cellLinks'
import { TEXT_ICONS } from './cellKind'
import { STATE_TONES, stateLabel } from './cellState'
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

const { t } = useI18n()
const connections = useConnectionsStore()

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

/**
 * Line under the name of a SQL cell: its state, or, for an up-to-date result,
 * its number of rows, or what its statement did.
 *
 * @param cell SQL cell.
 */
function detail(cell: NotebookCell): string {
  const { run } = props.runs.of(cell.id)
  const state = stateLabel(props.links.stateOf(cell), run, t)
  if (state !== '' || run === null) {
    return state
  }
  return run.columns.length > 0 || run.report === null
    ? formatRowCount(run.row_count, null)
    : outcomeSummary(run.report.verb, run.report.outcome)
}

/**
 * Engine of a cell: DuckDB for one that reads the results of the notebook,
 * that of its connection as last detected otherwise, absent while unknown.
 *
 * @param cell Cell.
 */
function engineOf({
  source,
}: NotebookCell): { flavor: Flavor; version: string | null } | undefined {
  if (source?.kind === 'notebook') {
    return { flavor: 'duckdb', version: null }
  }
  return (
    connections.connections.find((connection) => connection.id === source?.connection_id)?.probe ??
    undefined
  )
}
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
          class="flex h-12 min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-control px-3 text-start text-fg hover:bg-surface-raised aria-[current=true]:bg-primary/15 aria-[current=true]:text-fg-strong"
          :aria-current="cell.id === activeId"
          @click="emit('go', cell.id)"
        >
          <!-- As wide for a dot as for an icon: the names are aligned. -->
          <span class="flex w-4 shrink-0 justify-center">
            <span
              v-if="cell.kind === 'sql'"
              class="size-2 rounded-full"
              :class="STATE_TONES[links.stateOf(cell)].dot"
            />
            <component
              :is="TEXT_ICONS[cell.kind]"
              v-else
              class="size-4 text-fg-secondary"
              aria-hidden="true"
            />
          </span>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-mono font-medium text-fg-strong">{{ cell.name }}</span>
            <span
              v-if="cell.kind === 'sql'"
              class="truncate text-sm"
              :class="STATE_TONES[links.stateOf(cell)].text"
            >
              {{ detail(cell) }}
            </span>
            <span v-else class="truncate text-sm text-fg-secondary">
              {{
                cell.kind === 'markdown' ? $t('notebook.kind.markdown') : $t('notebook.kind.html')
              }}
            </span>
          </span>
          <connection-flavor-badge
            v-if="engineOf(cell)"
            class="shrink-0"
            :flavor="engineOf(cell)!.flavor"
            :version="engineOf(cell)!.version"
          />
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
