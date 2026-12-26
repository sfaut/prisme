<!--
  Cell of a notebook, SQL or text, in its frame: on the left its spine, by
  which it is moved (dragged, or with the up and down arrows); its header:
  name changed in place, source of a SQL cell, displays, deletion, run; then
  its content. The active cell has a coloured frame.
-->
<script setup lang="ts">
import { GripVertical, Play, Trash } from '@lucide/vue'
import { computed, useTemplateRef } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import UiButton from '@/components/ui/UiButton.vue'
import { cellDisplay, defaultCellName, useNotebookCellsStore } from '@/stores/notebookCells'

import { cellNameRefusal } from './cellName'
import NotebookCellSource from './NotebookCellSource.vue'
import NotebookSqlArea from './NotebookSqlArea.vue'
import NotebookTextBody from './NotebookTextBody.vue'
import NotebookTitle from './NotebookTitle.vue'
import NotebookViewSwitch from './NotebookViewSwitch.vue'

const props = defineProps<{
  /**
   * Id of the notebook.
   */
  notebookId: number
  /**
   * Cell shown.
   */
  cell: NotebookCell
  /**
   * Is it the active cell?
   */
  active: boolean
}>()

const emit = defineEmits<{
  /**
   * The user deletes the cell: to be confirmed.
   */
  remove: []
  /**
   * The user renames the cell.
   */
  rename: [name: string]
  /**
   * The user starts dragging the cell by its spine.
   */
  dragStart: [event: DragEvent]
  /**
   * The user moves the cell by one rank, up (-1) or down (1).
   */
  step: [by: -1 | 1]
}>()

const cells = useNotebookCellsStore()

const content = useTemplateRef<{ focus: () => void }>('content')

/**
 * What the cell shows.
 */
const view = computed({
  get: () => cellDisplay(props.cell).view,
  set: (view) => cells.changeDisplay(props.cell, { view }),
})

/**
 * Why a name is refused, `null` for a name accepted.
 *
 * @param name Name being typed.
 */
function refusal(name: string): string | null {
  const others = (cells.cells[props.notebookId] ?? []).filter((cell) => cell.id !== props.cell.id)
  return cellNameRefusal(
    name,
    others.map((cell) => cell.name),
  )
}

/**
 * Runs the cell: a text cell shows its rendering alone.
 */
function run(): void {
  if (props.cell.kind !== 'sql') {
    view.value = 'result'
  }
}

defineExpose({
  /**
   * Gives the focus to the editor of the cell.
   */
  focus: () => content.value?.focus(),
})
</script>

<template>
  <article
    class="flex rounded-control border bg-surface"
    :class="active ? 'border-primary' : 'border-line'"
    :aria-label="cell.name"
  >
    <div
      class="flex w-7 shrink-0 cursor-grab justify-center rounded-s-control border-e border-line py-3 text-fg-faint hover:text-fg-strong active:cursor-grabbing"
      role="button"
      tabindex="0"
      draggable="true"
      :aria-label="$t('notebook.cell.move')"
      @dragstart="emit('dragStart', $event)"
      @keydown.up.prevent="emit('step', -1)"
      @keydown.down.prevent="emit('step', 1)"
    >
      <GripVertical class="sticky top-3 size-5" aria-hidden="true" />
    </div>
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="flex items-center gap-3 py-2 ps-3 pe-2">
        <notebook-title
          cell
          :name="cell.name"
          :default-name="defaultCellName(cell)"
          :refusal="refusal"
          @rename="(name) => emit('rename', name)"
        />
        <notebook-cell-source
          v-if="cell.source"
          :model-value="cell.source"
          @update:model-value="(source) => cells.setSource(notebookId, cell, source)"
        />
        <span v-else class="text-fg-secondary">
          {{ cell.kind === 'markdown' ? $t('notebook.kind.markdown') : $t('notebook.kind.html') }}
        </span>
        <div class="flex min-w-0 flex-1 items-center justify-end gap-3">
          <notebook-view-switch v-model="view" :sql="cell.kind === 'sql'" />
          <ui-button
            :icon="Trash"
            variant="ghost"
            :aria-label="$t('notebook.cell.remove')"
            @click="emit('remove')"
          />
          <ui-button
            v-if="cell.kind !== 'sql'"
            :label="$t('editor.run.label')"
            :icon="Play"
            variant="solid"
            tone="primary"
            @click="run"
          />
        </div>
      </header>
      <notebook-text-body v-if="cell.kind !== 'sql'" ref="content" :cell="cell" @run="run" />
      <div v-else class="flex flex-col border-t border-line">
        <notebook-sql-area v-if="view !== 'result'" ref="content" :cell="cell" @run="run" />
        <p class="px-3 py-3 text-fg-secondary">{{ $t('notebook.cell.never_run') }}</p>
      </div>
    </div>
  </article>
</template>
