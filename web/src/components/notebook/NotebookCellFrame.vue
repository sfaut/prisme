<!--
  Cell of a notebook, SQL, text or chart, in its frame: on the left its spine, by
  which it is moved (dragged, or with the up and down arrows); its header:
  name changed in place, source of a SQL cell, displays, deletion, run; then
  its content. The active cell has a coloured frame. A SQL cell writes its
  state in its header, whose color its spine takes, and a bar at the bottom of
  its header follows its run.

  Folded, the cell is its header, of the same height: what stays in it (grip,
  chevron, name, source, state, run) keeps its place, the source without its
  list; the number of rows comes in, as does the icon of a text cell; the rest
  goes. Folded cells that follow one another
  touch (`joinedAbove`, `joinedBelow`): one frame, a line between two cells.
  The height glides from one to the other, as that of the panels
  (`SplitPanel.vue`): the content stays until it is closed, and scrolls in the
  room it has meanwhile.
-->
<script setup lang="ts">
import {
  ChevronDown,
  ChevronRight,
  GripVertical,
  Play,
  SlidersHorizontal,
  Square,
  Trash,
} from '@lucide/vue'
import { computed, nextTick, provide, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { formatRowCount } from '@/api/querySession/labels'
import ResultTabActions from '@/components/result/ResultTabActions.vue'
import { DOCUMENT_EXPLORER, injectDocumentExplorer } from '@/components/explorer/documentExplorer'
import UiButton from '@/components/ui/UiButton.vue'
import UiProgressLine from '@/components/ui/UiProgressLine.vue'
import { vTooltip } from '@/components/ui/tooltip'
import {
  cellDisplay,
  defaultCellName,
  showsResult,
  useNotebookCellsStore,
} from '@/stores/notebookCells'

import { cellNameRefusal } from './cellName'
import { type NotebookLinks, outdatedReason } from './cellLinks'
import { useSourceEngine } from './cellEngine'
import { cellServer } from './cellServer'
import { KIND_ICONS } from './cellKind'
import { STATE_TONES, stateLabel } from './cellState'
import { ranCell } from './chartSource'
import NotebookCellResult from './NotebookCellResult.vue'
import NotebookCellSource from './NotebookCellSource.vue'
import NotebookChartBody from './NotebookChartBody.vue'
import NotebookChartSource from './NotebookChartSource.vue'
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
  /**
   * Is it folded, right under a folded cell?
   */
  joinedAbove: boolean
  /**
   * Is it folded, right above a folded cell?
   */
  joinedBelow: boolean
  /**
   * Is the cell that touches it, below, the active one? The line between them
   * is part of its frame.
   */
  activeBelow: boolean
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
const engineOf = useSourceEngine()

const content = useTemplateRef<{ focus: () => void }>('content')

const result = useTemplateRef<InstanceType<typeof NotebookCellResult>>('result')

// The explorer of the notebook names the cell of the values it shows.
provide(DOCUMENT_EXPLORER, { ...injectDocumentExplorer(), source: () => props.cell.name })

/**
 * Cell whose runs this one shows: itself, or the one that a chart draws;
 * `null` for a chart without one.
 */
const ran = computed(() => ranCell(props.cell, cells.cells[props.notebookId] ?? []))

/**
 * Does the cell show runs: SQL, or a chart of a SQL cell?
 */
const runnable = computed(() => props.cell.kind === 'sql' || props.cell.kind === 'chart')

/**
 * State of a SQL cell, or of the one that a chart draws.
 */
const state = computed(() => props.links.stateOf(props.cell))

/**
 * State written in the header; nothing for a cell whose result is that of
 * its text.
 */
const said = computed(() => {
  const reason = props.links.outdatedOf(props.cell)
  return reason === null
    ? ran.value === null
      ? ''
      : stateLabel(state.value, props.runs.of(ran.value.id).run, t)
    : t('notebook.state.outdated_because', { reason: outdatedReason(reason, t) })
})

/**
 * Progress of the cell that runs, `null` otherwise.
 */
const progress = computed(() => (ran.value ? props.runs.progressOf(ran.value.id) : null))

/**
 * Result shown, whose buttons are in the header.
 */
const shown = computed(() => (showsResult(props.cell) ? props.runs.shown(props.cell.id) : null))

/**
 * Server of the cell: that of its session, else as last seen.
 */
const server = computed(() => {
  const source = sourceOf(props.cell)
  return cellServer(
    source === null ? null : (props.runs.channels.get(source)?.session.state.server ?? null),
    engineOf(source),
  )
})

/**
 * Chart of the cell.
 */
const chart = computed(() => cellDisplay(props.cell).chart)

/**
 * What the cell shows.
 */
const view = computed({
  get: () => cellDisplay(props.cell).view,
  set: (view) => cells.changeDisplay(props.cell, { view }),
})

/**
 * Is the cell folded?
 */
const folded = computed(() => cellDisplay(props.cell).folded)

/**
 * Is the content in the page? Until the end of its transition when the cell
 * folds.
 */
const opened = ref(!folded.value)

/**
 * Is the cell folding or unfolding?
 */
const moving = ref(false)

const body = useTemplateRef<HTMLElement>('body')

/**
 * Number of foldings and unfoldings: only the last one ends the movement.
 */
let moves = 0

watch(folded, async () => {
  const move = ++moves
  opened.value = true
  moving.value = true
  await nextTick()
  // None with reduced motion: it ends at once.
  const transitions = body.value?.getAnimations?.() ?? []
  await Promise.allSettled(transitions.map((transition) => transition.finished))
  if (move === moves) {
    moving.value = false
    opened.value = !folded.value
  }
})

/**
 * Number of rows of the result, told by a folded cell; `''` without a result,
 * and during a run.
 */
const rowCount = computed(() => {
  const run = props.runs.of(props.cell.id).run
  return run === null || run.columns.length === 0 || props.runs.busy(props.cell.id)
    ? ''
    : formatRowCount(run.row_count, null)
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
 * Runs the cell: a text cell shows its rendering alone, unfolded, as it has no
 * other result; a folded SQL cell stays so. A chart runs the cell it draws.
 */
function run(): void {
  if (runnable.value) {
    if (ran.value) {
      void props.runs.run(ran.value)
    }
  } else {
    cells.changeDisplay(props.cell, { view: 'result', folded: false })
  }
}

/**
 * Unfolds a folded cell clicked in its header, but on a control: a button, or
 * the field of its name. The path of the click tells it, not its target: a
 * button that folds the cell changes its icon before the click gets here.
 *
 * @param event Click in the header.
 */
function unfold(event: MouseEvent): void {
  if (
    folded.value &&
    !event.composedPath().some((step) => step instanceof Element && step.matches('button, input'))
  ) {
    cells.changeDisplay(props.cell, { folded: false })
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
    class="group/cell relative flex rounded-control border bg-surface"
    :class="[
      active ? 'border-primary' : 'border-line',
      { 'rounded-t-none border-t-0': joinedAbove, 'rounded-b-none': joinedBelow },
      activeBelow && 'border-b-primary',
    ]"
    :data-active="active || undefined"
    :aria-label="cell.name"
  >
    <div
      class="flex w-7 shrink-0 cursor-grab items-start justify-center rounded-s-control border-e border-line hover:text-fg-strong active:cursor-grabbing"
      :class="[
        (runnable && STATE_TONES[state].spine) || 'text-fg-faint',
        { 'rounded-ss-none': joinedAbove, 'rounded-es-none': joinedBelow },
      ]"
      role="button"
      tabindex="0"
      draggable="true"
      :aria-label="$t('notebook.cell.move')"
      @dragstart="emit('dragStart', $event)"
      @keydown.up.prevent="emit('step', -1)"
      @keydown.down.prevent="emit('step', 1)"
    >
      <!-- As high as the header: the grip stands in the middle of it, folded or not. -->
      <span class="sticky top-0 flex h-12 items-center">
        <GripVertical class="size-5" aria-hidden="true" />
      </span>
    </div>
    <div class="flex min-w-0 flex-1 flex-col">
      <!-- By the keyboard, the chevron does the same. -->
      <header
        class="relative flex h-12 items-center gap-3 px-2"
        :class="{ 'cursor-pointer': folded }"
        @click="unfold"
      >
        <ui-button
          :icon="folded ? ChevronRight : ChevronDown"
          variant="ghost"
          small
          :aria-label="folded ? $t('notebook.cell.unfold') : $t('notebook.cell.fold')"
          :aria-expanded="!folded"
          @click="cells.changeDisplay(cell, { folded: !folded })"
        />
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
          :folded="folded"
          @update:model-value="(source) => cells.setSource(notebookId, cell, source)"
        />
        <notebook-chart-source
          v-else-if="cell.kind === 'chart'"
          :model-value="cell.text"
          :cells="cells.cells[notebookId] ?? []"
          :folded="folded"
          @update:model-value="(name) => cells.setText(cell, name)"
        />
        <component
          :is="KIND_ICONS[cell.kind]"
          v-else-if="folded && cell.kind !== 'sql'"
          class="size-5 shrink-0 text-fg-faint"
          aria-hidden="true"
        />
        <span v-else class="text-fg-secondary">
          {{ cell.kind === 'markdown' ? $t('notebook.kind.markdown') : $t('notebook.kind.html') }}
        </span>
        <span
          v-if="runnable && said"
          role="status"
          class="text-sm"
          :class="STATE_TONES[state].text"
        >
          {{ said }}
        </span>
        <div class="flex min-w-0 flex-1 items-center justify-end gap-3">
          <span v-if="folded && rowCount" class="text-sm text-fg-secondary">{{ rowCount }}</span>
          <notebook-view-switch
            v-if="!folded && cell.kind !== 'chart'"
            v-model="view"
            :sql="cell.kind === 'sql'"
          />
          <div v-if="!folded" class="flex items-center">
            <result-tab-actions
              v-if="shown"
              :tab="shown"
              :export-groups="result?.exportGroups"
              :chart="chart"
              @chart="(changed) => cells.changeDisplay(cell, { chart: changed })"
              @toggle-filter="shown.filterOpen = !shown.filterOpen"
            />
            <ui-button
              v-if="cell.kind === 'chart'"
              :icon="SlidersHorizontal"
              variant="ghost"
              :tone="chart.settings_open ? 'primary' : 'neutral'"
              small
              :aria-pressed="chart.settings_open"
              :aria-label="$t('chart.panel.title')"
              v-tooltip="$t('chart.panel.title')"
              @click="
                cells.changeDisplay(cell, {
                  chart: { ...chart, settings_open: !chart.settings_open },
                })
              "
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
            v-if="ran && runs.busy(ran.id)"
            :label="$t('notebook.cell.stop')"
            :icon="Square"
            variant="solid"
            tone="error"
            @click="runs.stop(ran.id)"
          />
          <ui-button
            v-else
            :label="$t('editor.run.label')"
            :icon="Play"
            variant="solid"
            tone="primary"
            :disabled="runnable && (ran === null || sourceOf(ran) === null)"
            @click="run"
          />
        </div>
        <ui-progress-line
          v-if="progress"
          class="absolute start-0 end-(--radius-control) bottom-0"
          :fraction="progress.fraction"
          :label="$t('notebook.cell.progress', { name: cell.name })"
        />
      </header>
      <div
        v-if="opened"
        ref="body"
        class="fold"
        :data-folded="folded || undefined"
        :data-moving="moving || undefined"
        :inert="folded"
      >
        <notebook-text-body v-if="!runnable" ref="content" :cell="cell" @run="run" />
        <notebook-chart-body
          v-else-if="cell.kind === 'chart'"
          :cell="cell"
          :drawn="ran"
          :runs="runs"
          :links="links"
        />
        <div v-else class="flex flex-col border-t border-line">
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
    </div>
  </article>
</template>

<style scoped>
@reference "@/assets/main.css";

/* One row, from none to all of the height of the content. */
.fold {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: 1fr;

  &[data-folded] {
    grid-template-rows: 0fr;
  }

  &[data-moving] {
    transition: grid-template-rows var(--default-transition-duration)
      var(--default-transition-timing-function);

    @starting-style {
      grid-template-rows: 0fr;
    }

    > * {
      min-block-size: 0;
      overflow: auto;
      scrollbar-width: none;
    }
  }
}

@media (prefers-reduced-motion: reduce) {
  .fold[data-moving] {
    transition: none;
  }
}
</style>
