<!--
  Page of a notebook: its header (name, width of the column, number of
  cells), then its cells in one column, on the sunken background, with an
  insertion line around each one (`docs/roadmaps/NOTEBOOK.md`, decisions 28
  to 30). A cell is dragged by its spine, and goes to the line nearest to
  the pointer. Folded cells that follow one another touch, in one frame. The
  header runs the whole notebook, or stops it, and folds or unfolds every cell. A confirmation
  comes before the deletion or the renaming of a cell that others read, and
  before a whole run that writes out of the notebook.
-->
<script setup lang="ts">
import { ChevronsDownUp, ChevronsUpDown, FastForward, Square } from '@lucide/vue'
import { computed, nextTick, provide, ref, shallowReactive, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { CellKind } from '@/api/generated/CellKind'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { Message } from '@/api/messages'
import { showsGrid } from '@/api/querySession/selectors'
import EditorTransactionBadge from '@/components/editor/EditorTransactionBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { notify } from '@/components/ui/toasts'
import { cellDisplay, useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'
import { formatBytes } from '@/utils/format'

import { useCellDrag } from './cellDrag'
import { type NotebookLinks, readingOrder } from './cellLinks'
import { GO_TO_CELL } from './goToCell'
import NotebookCellFrame from './NotebookCellFrame.vue'
import NotebookInsertLine from './NotebookInsertLine.vue'
import { nameRefusal } from './notebookName'
import type { NotebookRuns } from './notebookRuns'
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
  /**
   * Runs of the notebook.
   */
  runs: NotebookRuns
  /**
   * Links between its cells.
   */
  links: NotebookLinks
}>()

/**
 * Why the cells could not be read, `null` without a failure.
 */
const failure = defineModel<Message | null>('failure', { default: null })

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
 * Are the cells of two ranks that follow one another both folded? They touch.
 *
 * @param index Rank of the first one.
 */
function joined(index: number): boolean {
  const pair = (cells.value ?? []).slice(Math.max(0, index), index + 2)
  return index >= 0 && pair.length === 2 && pair.every((cell) => cellDisplay(cell).folded)
}

/**
 * Is every cell folded?
 */
const allFolded = computed(() => (cells.value ?? []).every((cell) => cellDisplay(cell).folded))

/**
 * Folds every cell, or unfolds them all when they are folded.
 */
function foldAll(): void {
  const folded = !allFolded.value
  for (const cell of cells.value ?? []) {
    if (cellDisplay(cell).folded !== folded) {
      store.changeDisplay(cell, { folded })
    }
  }
}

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

provide(GO_TO_CELL, go)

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
 * Drag of a cell by its spine: the insertion lines receive it.
 */
const { dropAt, ...drag } = useCellDrag(
  () => cells.value ?? [],
  (cell) => elementOf(cell.id),
  (from, to) => void store.move(props.notebook.id, from, to),
)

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
 * Renaming that waits for a confirmation, as other cells read the cell under
 * its present name; `null` for none.
 */
const renamed = ref<{ cell: NotebookCell; name: string } | null>(null)

/**
 * Is the confirmation of the renaming open?
 */
const renaming = ref(false)

/**
 * Renames a cell, after a confirmation when others read it. Another case of
 * the same name still designates it, and the charts follow the new one.
 *
 * @param cell Cell.
 * @param name New name.
 */
function askRenaming(cell: NotebookCell, name: string): void {
  const same = cell.name.toLowerCase() === name.trim().toLowerCase()
  if (same || readerNames(cell, 'sql').count === 0) {
    void store.rename(props.notebook.id, cell, name)
    return
  }
  renamed.value = { cell, name }
  renaming.value = true
}

/**
 * Renames the cell, once confirmed.
 */
function rename(): void {
  renaming.value = false
  if (renamed.value) {
    void store.rename(props.notebook.id, renamed.value.cell, renamed.value.name)
  }
}

/**
 * Names of the cells that read a cell, `''` for none.
 *
 * @param cell Cell, `null` for none.
 * @param kind Kind of the readers named; absent, every one.
 */
function readerNames(
  cell: NotebookCell | null | undefined,
  kind?: CellKind,
): { names: string; count: number } {
  const readers = (cell ? props.links.readers(cell.id) : []).filter(
    (reader) => kind === undefined || reader.kind === kind,
  )
  return { names: readers.map((reader) => reader.name).join(', '), count: readers.length }
}

/**
 * Does a cell run, or wait?
 */
const busy = computed(() => (cells.value ?? []).some((cell) => props.runs.busy(cell.id)))

/**
 * Cells that write out of the notebook, named before the whole notebook
 * runs.
 */
const writing = ref<NotebookCell[]>([])

/**
 * Is the confirmation of the run of the whole notebook open?
 */
const launching = ref(false)

/**
 * Runs the whole notebook, after a confirmation when a cell writes in a
 * database. The links are those of the texts on screen, saved first.
 */
async function askRunAll(): Promise<void> {
  await store.flush(props.notebook.id)
  const links = await props.links.read()
  if (links === null) {
    notify(t('notebook.run_all.unread'), 'error')
    return
  }
  const writers = new Set(links.filter((link) => link.writes).map((link) => link.cell_id))
  writing.value = (cells.value ?? []).filter((cell) => writers.has(cell.id))
  if (writing.value.length > 0) {
    launching.value = true
  } else {
    runAll()
  }
}

/**
 * Runs the whole notebook: its SQL cells, each one after those it reads, and
 * its text cells, shown as rendered.
 */
function runAll(): void {
  launching.value = false
  const all = cells.value ?? []
  for (const cell of all) {
    if (['markdown', 'html'].includes(cell.kind) && cellDisplay(cell).view !== 'result') {
      store.changeDisplay(cell, { view: 'result' })
    }
  }
  const sql = all.filter((cell) => cell.kind === 'sql')
  const order = readingOrder(
    sql.map((cell) => cell.id),
    (id) => props.links.reads(id).map((cell) => cell.id),
  )
  props.runs.runAll(
    order.map((id) => sql.find((cell) => cell.id === id)!),
    props.links.reads,
  )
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

// The place comes back once the cells are read.
watch(
  () => cells.value !== undefined,
  (read) => read && restoreScroll(),
  { immediate: true },
)

/**
 * Last active cell that shows a grid: the data explorer follows it.
 */
const followed = ref<number | null>(null)

watch(
  () => {
    const tab =
      display.value.active_cell === null ? null : props.runs.shown(display.value.active_cell)
    return tab !== null && showsGrid(tab) ? display.value.active_cell : null
  },
  (cellId) => {
    if (cellId !== null) {
      followed.value = cellId
    }
  },
  { immediate: true },
)

/**
 * Digits of the gutters: those of the row numbers of the largest result, so
 * that every cell has the same ones.
 */
const gutter = computed(() => {
  const digits = String(props.runs.largest.value).length
  return { '--gutter-digits': Math.max(4, digits) }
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
      <ui-button
        v-if="busy"
        :label="$t('notebook.run_all.stop')"
        :icon="Square"
        variant="solid"
        tone="error"
        @click="runs.stopAll()"
      />
      <ui-button
        v-else
        :label="$t('notebook.run_all.label')"
        :icon="FastForward"
        variant="solid"
        tone="primary"
        :disabled="!cells?.some((cell) => cell.text.trim() !== '')"
        @click="askRunAll"
      />
      <ui-button
        :label="allFolded ? $t('notebook.unfold_all') : $t('notebook.fold_all')"
        :icon="allFolded ? ChevronsUpDown : ChevronsDownUp"
        :disabled="!cells?.length"
        @click="foldAll"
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
      <editor-transaction-badge
        v-for="transaction in runs.transactions.value"
        :key="transaction.source"
        :failed="transaction.failed"
      />
      <p v-if="cells" class="flex-1 text-end text-sm text-fg-secondary">
        {{ $t('notebook.cells', { count: cells.length }, cells.length) }}
        <template v-if="runs.memory.value > 0">
          · {{ $t('result.status.memory', { size: formatBytes(runs.memory.value) }) }}
        </template>
      </p>
    </header>
    <ui-message v-if="failure" tone="error" :message="failure" @close="failure = null" />
    <div
      ref="page"
      class="min-h-0 flex-1 [scrollbar-gutter:stable] overflow-y-auto bg-surface-sunken"
      @scroll.passive="onScroll"
      @dragenter="drag.over"
      @dragover="drag.over"
      @drop.prevent="drag.drop"
      @dragend="drag.end"
    >
      <div
        v-if="cells"
        class="flex flex-col justify-self-center px-4"
        :style="{ inlineSize: `${display.width_percent}%`, ...gutter }"
      >
        <notebook-insert-line
          :alone="cells.length === 0"
          :joined="false"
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
            :runs="runs"
            :links="links"
            :followed="active && cell.id === followed"
            :joined-above="joined(index - 1)"
            :joined-below="joined(index)"
            :active-below="joined(index) && cells[index + 1]?.id === display.active_cell"
            @pointerdown="activate(cell.id)"
            @focusin="activate(cell.id)"
            @rename="(name) => askRenaming(cell, name)"
            @remove="askRemoval(cell)"
            @drag-start="(event) => drag.start(event, index)"
            @step="(by) => step(index, by)"
          />
          <notebook-insert-line
            :alone="false"
            :joined="joined(index)"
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
        <template v-if="removed?.kind === 'sql'">{{ $t('notebook.removal.sql') }}</template>
        <template v-else-if="removed?.kind === 'chart'">
          {{ $t('notebook.removal.chart') }}
        </template>
        <template v-else>{{ $t('notebook.removal.text') }}</template>
        <template v-if="readerNames(removed).count > 0">
          {{ $t('notebook.removal.readers', readerNames(removed), readerNames(removed).count) }}
        </template>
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
    <ui-dialog
      v-model:open="renaming"
      :title="
        $t('notebook.renaming.title', {
          name: renamed?.cell.name ?? '',
          new_name: renamed?.name ?? '',
        })
      "
    >
      <p class="text-fg-secondary">
        {{
          $t(
            'notebook.renaming.readers',
            readerNames(renamed?.cell, 'sql'),
            readerNames(renamed?.cell, 'sql').count,
          )
        }}
      </p>
      <template #footer>
        <div class="flex w-full justify-end gap-3">
          <ui-button :label="$t('app.ending.cancel')" @click="renaming = false" />
          <ui-button
            :label="$t('notebook.renaming.confirm')"
            variant="solid"
            tone="primary"
            @click="rename"
          />
        </div>
      </template>
    </ui-dialog>
    <ui-dialog v-model:open="launching" :title="$t('notebook.run_all.title')">
      <p class="text-fg-secondary">
        {{
          $t(
            'notebook.run_all.writes',
            { names: writing.map((cell) => cell.name).join(', '), count: writing.length },
            writing.length,
          )
        }}
      </p>
      <template #footer>
        <div class="flex w-full justify-end gap-3">
          <ui-button :label="$t('app.ending.cancel')" @click="launching = false" />
          <ui-button
            :label="$t('notebook.run_all.label')"
            variant="solid"
            tone="primary"
            @click="runAll"
          />
        </div>
      </template>
    </ui-dialog>
  </section>
</template>
