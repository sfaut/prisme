<!--
  Cell of a notebook, SQL or text, in its frame: on the left its spine, by
  which it is moved (dragged, or with the up and down arrows); its header:
  name changed in place, source of a SQL cell, displays, deletion, run; then
  its content. The active cell has a coloured frame. A SQL cell writes its
  state in its header, whose color its spine takes, and a bar under its header
  follows its run.
-->
<script setup lang="ts">
import { GripVertical, Play, Square, Trash } from '@lucide/vue'
import { computed, provide, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import ResultTabActions from '@/components/result/ResultTabActions.vue'
import { DOCUMENT_EXPLORER, injectDocumentExplorer } from '@/components/explorer/documentExplorer'
import UiButton from '@/components/ui/UiButton.vue'
import UiProgressLine from '@/components/ui/UiProgressLine.vue'
import { useConnectionsStore } from '@/stores/connections'
import { cellDisplay, defaultCellName, useNotebookCellsStore } from '@/stores/notebookCells'

import { cellNameRefusal } from './cellName'
import { type NotebookLinks, outdatedReason } from './cellLinks'
import { cellServer } from './cellServer'
import { STATE_TONES } from './cellState'
import NotebookCellResult from './NotebookCellResult.vue'
import NotebookCellSource from './NotebookCellSource.vue'
import NotebookSqlArea from './NotebookSqlArea.vue'
import { type NotebookRuns, sourceOf } from './notebookRuns'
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
  /**
   * Runs of the notebook.
   */
  runs: NotebookRuns
  /**
   * Links between the cells of the notebook.
   */
  links: NotebookLinks
  /**
   * Is its grid the last one used, which the data explorer follows?
   */
  followed: boolean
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

const { t } = useI18n()
const cells = useNotebookCellsStore()
const connections = useConnectionsStore()

const content = useTemplateRef<{ focus: () => void }>('content')

const result = useTemplateRef<InstanceType<typeof NotebookCellResult>>('result')

// The explorer of the notebook names the cell of the values it shows.
provide(DOCUMENT_EXPLORER, { ...injectDocumentExplorer(), source: () => props.cell.name })

/**
 * State of a SQL cell.
 */
const state = computed(() => props.links.stateOf(props.cell))

/**
 * State written in the header; nothing for a cell whose result is that of
 * its text.
 */
const stateLabel = computed(() => {
  switch (state.value) {
    case 'never':
      return t('notebook.state.never')
    case 'waiting':
      return t('notebook.state.waiting')
    case 'running':
      return t('notebook.state.running')
    case 'error':
      return t('notebook.state.error')
    case 'outdated':
      return t('notebook.state.outdated', {
        reason: outdatedReason(props.links.outdatedOf(props.cell)!, t),
      })
    case 'stopped':
      return props.runs.of(props.cell.id).run?.outcome === 'stopped'
        ? t('notebook.state.incomplete')
        : t('notebook.state.stopped')
    default:
      return ''
  }
})

/**
 * Progress of the cell that runs, `null` otherwise.
 */
const progress = computed(() => props.runs.progressOf(props.cell.id))

/**
 * Result shown, whose buttons are in the header.
 */
const shown = computed(() => (view.value === 'code' ? null : props.runs.shown(props.cell.id)))

/**
 * Server of the cell: that of its session, else as last seen.
 */
const server = computed(() => {
  const source = sourceOf(props.cell)
  return cellServer(
    source === null ? null : (props.runs.channels.get(source)?.session.state.server ?? null),
    source === 'results'
      ? source
      : connections.connections.find((connection) => connection.id === source),
  )
})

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
  if (props.cell.kind === 'sql') {
    void props.runs.run(props.cell)
  } else {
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
      class="flex w-7 shrink-0 cursor-grab justify-center rounded-s-control border-e border-line py-3 hover:text-fg-strong active:cursor-grabbing"
      :class="(cell.kind === 'sql' && STATE_TONES[state].spine) || 'text-fg-faint'"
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
        <span
          v-if="cell.kind === 'sql' && stateLabel"
          role="status"
          class="text-sm"
          :class="STATE_TONES[state].text"
        >
          {{ stateLabel }}
        </span>
        <div class="flex min-w-0 flex-1 items-center justify-end gap-3">
          <notebook-view-switch v-model="view" :sql="cell.kind === 'sql'" />
          <div class="flex items-center">
            <result-tab-actions
              v-if="shown"
              :tab="shown"
              :export-groups="result?.exportGroups"
              @toggle-filter="shown.filterOpen = !shown.filterOpen"
            />
            <ui-button
              :icon="Trash"
              variant="ghost"
              small
              :aria-label="$t('notebook.cell.remove')"
              @click="emit('remove')"
            />
          </div>
          <ui-button
            v-if="runs.busy(cell.id)"
            :label="$t('notebook.cell.stop')"
            :icon="Square"
            variant="solid"
            tone="error"
            @click="runs.stop(cell.id)"
          />
          <ui-button
            v-else
            :label="$t('editor.run.label')"
            :icon="Play"
            variant="solid"
            tone="primary"
            :disabled="cell.kind === 'sql' && sourceOf(cell) === null"
            @click="run"
          />
        </div>
      </header>
      <notebook-text-body v-if="cell.kind !== 'sql'" ref="content" :cell="cell" @run="run" />
      <div v-else class="relative flex flex-col border-t border-line">
        <ui-progress-line
          v-if="progress"
          class="absolute inset-x-0 top-0 z-1"
          :fraction="progress.fraction"
          :label="$t('notebook.cell.progress', { name: cell.name })"
        />
        <notebook-sql-area
          v-if="view !== 'result'"
          ref="content"
          :cell="cell"
          :server="server"
          :results="cell.source?.kind === 'notebook' ? runs.catalog.value : null"
          :failed="runs.of(cell.id).failed"
          @run="run"
        />
        <notebook-cell-result
          ref="result"
          :cell="cell"
          :runs="runs"
          :links="links"
          :followed="followed"
          :server="server"
        />
      </div>
    </div>
  </article>
</template>
