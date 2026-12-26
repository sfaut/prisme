<!--
  Page of a notebook: its header (name, width of the column, number of
  cells), then its cells in one column, on the sunken background, with an
  insertion line around each one (`docs/roadmaps/NOTEBOOK.md`, decisions 28
  to 30). A cell is dragged by its spine, and goes to the line nearest to
  the pointer. The deletion of a cell asks for a confirmation.
-->
<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowReactive, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessage } from '@/api/errorMessage'
import type { CellKind } from '@/api/generated/CellKind'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { Message } from '@/api/messages'
import { dropPosition } from '@/components/result/resultGrid'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'

import NotebookCellFrame from './NotebookCellFrame.vue'
import NotebookInsertLine from './NotebookInsertLine.vue'
import { nameRefusal } from './notebookName'
import NotebookTitle from './NotebookTitle.vue'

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

const { t } = useI18n()
const notebooks = useNotebooksStore()
const store = useNotebookCellsStore()

const page = useTemplateRef<HTMLElement>('page')

/**
 * Frames of the cells, by id.
 */
const frames = shallowReactive(new Map<number, InstanceType<typeof NotebookCellFrame>>())

/**
 * Display of the notebook.
 */
const display = computed(() => notebooks.displayOf(props.notebook))

/**
 * Cells of the notebook, `undefined` before they are read.
 */
const cells = computed(() => store.cells[props.notebook.id])

/**
 * Why the cells could not be read, `null` without a failure.
 */
const failure = ref<Message | null>(null)

/**
 * Widths offered, and the one of the notebook when it is another one.
 */
const widths = computed(() => {
  const offered = [100, 90, 80, 70, 60, 50]
  const all = offered.includes(display.value.width_percent)
    ? offered
    : [...offered, display.value.width_percent].sort((a, b) => b - a)
  return all.map((value) => ({ value, label: t('notebook.percent', { value }) }))
})

/**
 * Makes a cell the active one.
 *
 * @param cellId Id of the cell.
 */
function activate(cellId: number): void {
  if (display.value.active_cell !== cellId) {
    notebooks.changeDisplay(props.notebook, { active_cell: cellId })
  }
}

/**
 * Element of a cell.
 *
 * @param cellId Id of the cell.
 */
function elementOf(cellId: number): HTMLElement | undefined {
  return frames.get(cellId)?.$el as HTMLElement | undefined
}

/**
 * Goes to a cell: it becomes active, its top at the top of the page.
 *
 * @param cellId Id of the cell.
 */
function go(cellId: number): void {
  activate(cellId)
  elementOf(cellId)?.scrollIntoView({ block: 'start' })
}

/**
 * Inserts a cell, active and ready for typing.
 *
 * @param position Rank it takes.
 * @param kind What its text is.
 */
async function insert(position: number, kind: CellKind): Promise<void> {
  const cell = await store.insert(props.notebook.id, position, kind)
  if (cell) {
    activate(cell.id)
    await nextTick()
    elementOf(cell.id)?.scrollIntoView({ block: 'nearest' })
    frames.get(cell.id)?.focus()
  }
}

/**
 * Rank of the cell being dragged, `null` outside a drag.
 */
let dragged: number | null = null

/**
 * Rank of the line where the cell being dragged would go, `null` outside a
 * drag.
 */
const dropAt = ref<number | null>(null)

/**
 * Starts dragging a cell: its header follows the pointer.
 *
 * @param event Start of the drag.
 * @param index Rank of the cell.
 */
function startDrag(event: DragEvent, index: number): void {
  dragged = index
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', cells.value![index]!.name)
  }
}

/**
 * Follows a drag: the line nearest to the pointer is the target.
 *
 * @param event Move of the drag.
 */
function onDragOver(event: DragEvent): void {
  if (dragged === null) {
    return
  }
  event.preventDefault()
  const middles = cells.value!.map((cell) => {
    const box = elementOf(cell.id)!.getBoundingClientRect()
    return box.top + box.height / 2
  })
  dropAt.value = dropPosition(middles, event.clientY)
}

/**
 * Drops the cell being dragged on the target line.
 */
function onDrop(): void {
  if (dragged !== null && dropAt.value !== null) {
    void store.move(props.notebook.id, dragged, dropAt.value)
  }
}

/**
 * End of a drag, dropped or not.
 */
function endDrag(): void {
  dragged = null
  dropAt.value = null
}

/**
 * Moves a cell by one rank, its spine keeping the focus.
 *
 * @param index Rank of the cell.
 * @param by Up (-1) or down (1).
 */
async function step(index: number, by: -1 | 1): Promise<void> {
  const spine = document.activeElement
  const count = cells.value!.length
  if (index + by >= 0 && index + by < count) {
    const moved = store.move(props.notebook.id, index, by === 1 ? index + 2 : index - 1)
    await nextTick()
    if (spine instanceof HTMLElement) {
      spine.focus()
    }
    await moved
  }
}

/**
 * Cell whose deletion waits for a confirmation.
 */
const removed = ref<NotebookCell | null>(null)

/**
 * Is the confirmation open? The cell stays known while the window closes.
 */
const removing = ref(false)

/**
 * Asks for the confirmation of a deletion.
 *
 * @param cell Cell to delete.
 */
function askRemoval(cell: NotebookCell): void {
  removed.value = cell
  removing.value = true
}

/**
 * Deletes the cell, once confirmed.
 */
function remove(): void {
  removing.value = false
  if (removed.value) {
    void store.remove(props.notebook.id, removed.value.id)
  }
}

/**
 * Puts the page back where it was left.
 */
async function restoreScroll(): Promise<void> {
  await nextTick()
  page.value?.scrollTo({ top: display.value.scroll_top })
}

/**
 * Remembers the place in the page, on screen only: a hidden page has none.
 */
function onScroll(): void {
  const top = page.value?.scrollTop ?? 0
  if (props.active && top !== display.value.scroll_top) {
    notebooks.changeDisplay(props.notebook, { scroll_top: top })
  }
}

onMounted(async () => {
  try {
    await store.load(props.notebook.id)
    await restoreScroll()
  } catch (error) {
    failure.value = errorMessage(error)
  }
})

watch(
  () => props.active,
  (active) => active && restoreScroll(),
)

defineExpose({ go })
</script>

<template>
  <section class="flex min-h-0 min-w-0 flex-1 flex-col" :aria-label="notebook.name">
    <header class="flex items-center gap-4 border-b border-line px-4 py-3">
      <notebook-title
        :name="notebook.name"
        :default-name="$t('notebook.new_notebook')"
        :refusal="nameRefusal"
        @rename="(name) => notebooks.rename(notebook.id, name)"
      />
      <span class="flex items-center gap-2 text-fg-secondary">
        {{ $t('notebook.width') }}
        <ui-select
          :model-value="display.width_percent"
          :items="widths"
          :label="$t('notebook.width')"
          @update:model-value="
            (width) => width && notebooks.changeDisplay(notebook, { width_percent: width })
          "
        />
      </span>
      <p v-if="cells" class="flex-1 text-end text-sm text-fg-secondary">
        {{ $t('notebook.cells', { count: cells.length }, cells.length) }}
      </p>
    </header>
    <ui-message v-if="failure" tone="error" :message="failure" @close="failure = null" />
    <div
      ref="page"
      class="min-h-0 flex-1 overflow-y-auto bg-surface-sunken"
      @scroll.passive="onScroll"
      @dragover="onDragOver"
      @drop.prevent="onDrop"
      @dragend="endDrag"
    >
      <div
        v-if="cells"
        class="flex flex-col justify-self-center px-4"
        :style="{ inlineSize: `${display.width_percent}%` }"
      >
        <notebook-insert-line
          :alone="cells.length === 0"
          :target="dropAt === 0"
          @insert="(kind) => insert(0, kind)"
        />
        <template v-for="(cell, index) in cells" :key="cell.id">
          <notebook-cell-frame
            :ref="
              (frame) =>
                frame
                  ? frames.set(cell.id, frame as InstanceType<typeof NotebookCellFrame>)
                  : frames.delete(cell.id)
            "
            :notebook-id="notebook.id"
            :cell="cell"
            :active="cell.id === display.active_cell"
            @pointerdown="activate(cell.id)"
            @focusin="activate(cell.id)"
            @rename="(name) => store.rename(notebook.id, cell, name)"
            @remove="askRemoval(cell)"
            @drag-start="(event) => startDrag(event, index)"
            @step="(by) => step(index, by)"
          />
          <notebook-insert-line
            :alone="false"
            :target="dropAt === index + 1"
            @insert="(kind) => insert(index + 1, kind)"
          />
        </template>
      </div>
    </div>
    <ui-dialog
      v-model:open="removing"
      :title="$t('notebook.removal.title', { name: removed?.name ?? '' })"
    >
      <p class="text-fg-secondary">
        {{ removed?.kind === 'sql' ? $t('notebook.removal.sql') : $t('notebook.removal.text') }}
      </p>
      <template #footer>
        <div class="flex w-full justify-end gap-3">
          <ui-button :label="$t('app.ending.cancel')" @click="removing = false" />
          <ui-button
            :label="$t('notebook.removal.confirm')"
            variant="solid"
            tone="error"
            @click="remove"
          />
        </div>
      </template>
    </ui-dialog>
  </section>
</template>
