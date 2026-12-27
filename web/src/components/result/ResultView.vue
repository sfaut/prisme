<!--
  Result of a query, in the tab of an editor or in a cell of a notebook
  (`embedded`: the grid then has the height its cell gives it, without a
  frame of its own, and the slots `below` and `status` put the line that sets
  this height under it and the links of the cell at the end of the status
  bar). Content: error if any, form of the user filter, result
  grid, then the status bar, one item each:

  - number of rows, with a grid: those received, preceded by those the user
    filter keeps ("120 / 5 000 lignes"); while the rows of an ended query
    are still arriving (saved rows read again, or taken back by the session),
    those received out of those awaited ("Chargement : 120 000 / 1 000 000
    lignes"), followed by those the user filter keeps;
  - execution time of the query by the server (until the columns arrive);
  - while the query runs, its stage as its engine names it (MySQL, MariaDB:
    "Copying to tmp table");
  - transfer and display time of the rows, then the received volume, the
    memory the rows take in the page, estimated, and the throughput;
  - end of the execution, date and time to the second: the instant the
    result reflects.

  During the query, the number of rows, the durations and the volume change
  once per second (shared clock, `clock.ts`); at the end, they take their
  final value at once. A query without a grid (waiting, failed, or without
  columns) shows only its durations. Without a grid, the free room keeps the
  status bar at the bottom, and shows "Calcul en cours…" with a spinner until
  the query ends. A statement without columns that succeeded then shows what
  it did (`outcomeSummary`: "3 lignes insérées", "2 lignes modifiées sur 3
  trouvées"), from its verb and from what its engine reported, repeated at
  the start of the status bar, with the id of the row it inserted under it. Its
  warnings, when the engine counted some, turn its icon into a warning and
  show as a badge in the status bar ("2 avertissements"); their text follows
  the summary, one line each, level and code first ("Avertissement 1265"),
  then how many the engine did not keep. The free room scrolls when they do
  not fit.

  The user filter belongs to the tab (`filter`, `v-model:filter`): its form
  (`ResultFilter.vue`) shows above the grid while its button, right of the
  result tabs, keeps it expanded. New columns make it global, its text kept:
  the index of a targeted column would point to another column.

  A query stopped by the user (`interrupted`) shows no error: its grid holds
  the rows received, the status bar starts with a "Résultat tronqué" badge;
  stopped before its columns, it says "Requête arrêtée.".

  The grid comes right under the line of the result tabs, which takes the
  place of its frame's top border; the error, the filter's form or the
  durations, when they come first, keep a little room under that line.

  During a refresh, the previous result stays displayed until the new
  columns arrive.

  A chart can take the place of the grid (`ChartResult.vue`), on the rows that
  the filter keeps.

  The tab gives the menu of its export button (`exportGroups`,
  `resultExports.ts`), which the editor view draws right of the result tabs,
  beside the refresh and filter buttons (`ResultTabActions.vue`), its choices
  grouped by destination: file, clipboard, editor. It downloads the result as
  CSV for Excel in French (`csv.ts`): the selection of the grid, or the whole
  displayed result without one, sorted and filtered as on screen, its columns
  in the displayed order. The file is built in the page, by chunks of rows. The
  same rows can become a CTE (`cte.ts`): downloaded or copied, for MySQL or
  MariaDB, or written in the editor in the dialect of its server, which the
  editor view does (`insert-cte`). Columns sharing a name, or a discontinuous
  selection, refuse it. The selection can also become an `IN` clause
  (`inClause.ts`), in the dialect of the editor's server: copied, or written at
  the editor's cursor (`insert-in`). It needs a selection whose rows are all
  selected on the same columns; otherwise its choices stay inactive, their
  tooltip saying why. The menu also offers the full result: the server runs the
  query again, as it is written, without the limit of Prisme, on the current
  namespace of the editor (`export-full`), and writes its rows in the displayed
  order of the columns, neither sorted nor filtered by the grid; the exports
  manager of the top bar follows it (`stores/exports.ts`). Its total, when
  known in advance, gives a completed share: the number of rows of a displayed
  result that the limit did not cut.
-->
<script setup lang="ts">
import { CircleCheck, LoaderCircle, TriangleAlert } from '@lucide/vue'
import {
  type ComponentPublicInstance,
  type StyleValue,
  computed,
  defineAsyncComponent,
  ref,
  useTemplateRef,
  watch,
} from 'vue'

import type { NoticeLevel } from '@/api/generated/NoticeLevel'
import type { ResultChart } from '@/api/generated/ResultChart'
import type { GridLayout, QueryTab, UserFilter } from '@/api/querySession/state'
import {
  executionDuration,
  memoryEstimate,
  runningStage,
  failed,
  shownResult,
  showsGrid,
  transferDuration,
} from '@/api/querySession/selectors'
import {
  formatRowCount,
  NOTICE_LABELS,
  droppedNotices,
  formatWarnings,
  insertedIdLabel,
  outcomeSummary,
} from '@/api/querySession/labels'
import { formatBytes, formatDuration, formatInstant } from '@/utils/format'

import { useClock } from '@/utils/clock'
import type { FullExport } from './fullExport'
import { sameColumns } from './resultGrid'
import { type ResultServer, useResultExports } from './resultExports'
import ResultFilter from './ResultFilter.vue'
import ResultGrid from './ResultGrid.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiStatusBar from '@/components/ui/UiStatusBar.vue'
import { vTooltip } from '@/components/ui/tooltip'

// The charts load with the first one shown.
const ChartResult = defineAsyncComponent(() => import('@/components/chart/ChartResult.vue'))

const props = defineProps<{
  /**
   * Displayed query.
   */
  tab: QueryTab
  /**
   * Is the tab on screen (active tab of the active editor)? Its grid then
   * feeds the data explorer.
   */
  displayed: boolean
  /**
   * Server of the editor, `null` until its session is ready: its flavor,
   * its version and its modes write the CTE.
   */
  server: ResultServer | null
  /**
   * Width of an indentation level of the editor, in spaces.
   */
  indentSize: number
  /**
   * Is it the result of a cell of a notebook, its height that of the grid?
   */
  embedded?: boolean
  /**
   * Style of the grid of a cell: its height.
   */
  gridStyle?: StyleValue
  /**
   * Chart of the result, absent where none can take the place of the grid.
   */
  chart?: ResultChart
}>()

const emit = defineEmits<{
  /**
   * The layout of the grid changed: the document keeps it, and saves it.
   */
  layout: [layout: GridLayout | null]
  /**
   * The user filter, or its form, changed: the document saves it.
   */
  filtered: []
  /**
   * The user writes the rows as a CTE in the editor, in the dialect of its
   * server.
   */
  'insert-cte': [query: string]
  /**
   * The user writes the selection as an `IN` clause at the editor's cursor.
   */
  'insert-in': [clause: string]
  /**
   * The user exports the full result, which the server writes by running the
   * query again.
   */
  'export-full': [requested: FullExport]
  /**
   * The chart, or its settings, changed: the document keeps it, and saves it.
   */
  chart: [chart: ResultChart]
}>()

/**
 * User filter of the tab's grid.
 */
const filter = defineModel<UserFilter>('filter', { required: true })

const clock = useClock()

/**
 * Displayed result (see `shownResult`).
 */
const shown = computed(() => shownResult(props.tab))

/**
 * Error shown in a banner: none for a query stopped by the user, whose rows
 * stay a result.
 */
const shownError = computed(() => (failed(props.tab) ? props.tab.error : null))

/**
 * What a statement without columns did, once it succeeded; `null` for a
 * result with a grid, a query running, failed or stopped.
 */
const summary = computed(() => {
  const result = shown.value
  if (result === null || showsGrid(props.tab) || !props.tab.done || props.tab.error !== null) {
    return null
  }
  return outcomeSummary(result.verb, result.outcome)
})

/**
 * Id of the row a statement without columns inserted, under its summary;
 * `null` without a summary or without an id.
 */
const insertedId = computed(() =>
  summary.value === null || shown.value === null ? null : insertedIdLabel(shown.value.outcome),
)

/**
 * Number of warnings of a statement without columns, 0 without a summary or
 * when the engine counted none.
 */
const warningCount = computed(() =>
  summary.value === null ? 0 : (shown.value?.outcome.warnings ?? 0),
)

/**
 * Warnings and notes of a statement without columns, as the engine sent
 * them; empty without a summary.
 */
const notices = computed(() =>
  summary.value === null || shown.value === null ? [] : shown.value.outcome.notices,
)

/**
 * Number of warnings the engine counted without keeping them.
 */
const dropped = computed(() =>
  summary.value === null || shown.value === null ? 0 : droppedNotices(shown.value.outcome),
)

/**
 * Color of the level of a notice, the classes written out so that Tailwind
 * finds them.
 */
const NOTICE_TONES: Record<NoticeLevel, string> = {
  note: 'text-info',
  warning: 'text-warning',
  error: 'text-error',
}

/**
 * Was the reception of the rows stopped by the user? The grid then holds
 * those received before the stop.
 */
const cut = computed(() => props.tab.interrupted && showsGrid(props.tab))

// New columns: a targeted filter becomes global, its text kept. The same
// columns again (a session resumed after a reconnection) keep it. The
// filter carried over from the tab a new run replaced (`grid`) keeps its
// column only if the columns are the same.
watch(
  () => shown.value?.columns,
  (columns, previous) => {
    const made = previous ?? props.tab.grid?.columns
    if (
      columns !== undefined &&
      made !== undefined &&
      !sameColumns(columns, made) &&
      filter.value.column !== null
    ) {
      filter.value = { ...filter.value, column: null }
    }
  },
  { immediate: true },
)

// The filter and its form are part of the display that the document saves.
watch(
  () => [props.tab.filter, props.tab.filterOpen],
  () => emit('filtered'),
)

const grid = useTemplateRef<InstanceType<typeof ResultGrid>>('grid')
const drawing = useTemplateRef<ComponentPublicInstance>('drawing')

/**
 * Does the chart take the place of the grid? The grid stays mounted, hidden:
 * it keeps its scroll, the rows its filter keeps, and what it exports.
 */
const charted = computed(() => props.chart?.shown === true)

/**
 * Number of rows the user filter keeps, `null` without a filter.
 */
const keptCount = computed(() =>
  filter.value.text === '' ? null : (grid.value?.keptCount ?? null),
)

/**
 * Number of rows shown in the status bar: read on each tick of the clock,
 * and at the end of the query.
 */
const shownCount = ref(shown.value?.rowCount ?? 0)

/**
 * Received volume shown in the status bar, in bytes, read like the number of
 * rows.
 */
const shownBytes = ref(props.tab.bytes)

/**
 * Memory of the rows shown in the status bar, in bytes, estimated; read like
 * the received volume, which it is deduced from.
 */
const shownMemory = ref(memoryEstimate(props.tab))

watch(
  [clock, () => props.tab.done, shown],
  () => {
    shownCount.value = shown.value?.rowCount ?? 0
    shownBytes.value = props.tab.bytes
    shownMemory.value = memoryEstimate(props.tab)
  },
  { immediate: true },
)

/**
 * Instant the durations are measured at: the clock's during the query, the
 * current one after, so that an ended query is no longer redrawn on each tick.
 */
const now = computed(() =>
  props.tab.startedAt !== null && !props.tab.done ? clock.value : performance.now(),
)

/**
 * Execution time of the query, in milliseconds; `null` while it waits for
 * its turn.
 */
const execution = computed(() => executionDuration(props.tab, now.value))

/**
 * Stage of the running query, as its engine names it; `null` otherwise.
 */
const stage = computed(() => runningStage(props.tab))

/**
 * Transfer time of the rows, in milliseconds; `null` before the columns.
 */
const transfer = computed(() => transferDuration(props.tab, now.value))

/**
 * Throughput of the transfer, in bytes per second; `null` before it has
 * lasted.
 */
const rate = computed(() =>
  transfer.value === null || transfer.value <= 0
    ? null
    : (shownBytes.value * 1000) / transfer.value,
)

/**
 * Does the status bar have an item to show?
 */
const hasStatus = computed(
  () =>
    showsGrid(props.tab) ||
    summary.value !== null ||
    execution.value !== null ||
    transfer.value !== null,
)

const { exportGroups } = useResultExports(
  props,
  shown,
  grid,
  props.embedded
    ? null
    : {
        insertCte: (query) => emit('insert-cte', query),
        insertIn: (clause) => emit('insert-in', clause),
        exportFull: (requested) => emit('export-full', requested),
      },
)

defineExpose({
  /**
   * Element of the grid, or of the chart in its place, `null` without one.
   */
  gridElement: computed(
    () => ((charted.value ? drawing : grid).value?.$el as HTMLElement | undefined) ?? null,
  ),
  exportGroups,
})
</script>

<template>
  <!--
    min-w-0: without it, the tab (flex item of a row) never shrinks below the
    width of its content, and a wide grid overflowed, cut off on the right,
    instead of scrolling in its own area.
  -->
  <div class="flex min-h-0 min-w-0 flex-1 flex-col" :class="{ 'h-full gap-3': !embedded }">
    <ui-message v-if="shownError" tone="error" :message="shownError" />
    <ui-message
      v-else-if="tab.interrupted && !showsGrid(tab)"
      tone="info"
      :message="$t('result.status.interrupted')"
    />
    <result-filter
      v-if="shown && showsGrid(tab) && tab.filterOpen"
      v-model="filter"
      :class="{ 'px-3 py-2': embedded }"
      :columns="shown.columns"
    />
    <chart-result
      v-if="charted && shown && showsGrid(tab)"
      ref="drawing"
      :class="embedded ? 'h-108 flex-none' : 'rounded-control border border-line'"
      :style="gridStyle"
      :tab="tab"
      :chart="chart!"
      @change="(changed) => emit('chart', changed)"
    />
    <result-grid
      v-if="shown && showsGrid(tab)"
      v-show="!charted"
      ref="grid"
      :class="{ frameless: embedded }"
      :filter="filter"
      :columns="shown.columns"
      :right-aligned="shown.rightAligned"
      :column-types="shown.columnTypes"
      :rows="shown.rows"
      :row-count="shown.rowCount"
      :layout="tab.grid"
      :displayed="displayed && !charted"
      :style="gridStyle"
      @update:layout="(layout) => emit('layout', layout)"
    />
    <!--
      Without a grid, this block takes its room and keeps the status bar at the
      bottom; it says the query runs until it ends, then what it did.
    -->
    <div
      v-else
      role="status"
      class="flex min-h-0 flex-1 items-center-safe justify-center gap-3 overflow-auto text-base text-fg-secondary"
      :class="{ 'px-3 py-3': embedded }"
    >
      <template v-if="!tab.done">
        <LoaderCircle class="size-5 animate-spin" aria-hidden="true" />
        {{ $t('result.status.computing') }}
      </template>
      <template v-else-if="summary !== null">
        <TriangleAlert v-if="warningCount > 0" class="size-5 text-warning" aria-hidden="true" />
        <CircleCheck v-else class="size-5 text-success" aria-hidden="true" />
        <div class="flex min-w-0 flex-col gap-1">
          <span class="text-fg">{{ summary }}</span>
          <span v-if="insertedId !== null">{{ insertedId }}</span>
          <ul v-if="notices.length > 0" class="flex flex-col gap-1">
            <li v-for="(notice, index) in notices" :key="index" class="flex gap-2">
              <span class="shrink-0 font-medium" :class="NOTICE_TONES[notice.level]">
                {{ NOTICE_LABELS[notice.level]() }} {{ notice.code }}
              </span>
              <span class="wrap-break-word text-fg">{{ notice.message }}</span>
            </li>
          </ul>
          <span v-if="dropped > 0">
            {{ $t('result.status.dropped', { warnings: formatWarnings(dropped) }) }}
          </span>
        </div>
      </template>
    </div>
    <div
      v-if="hasStatus || $slots.status"
      class="flex items-center gap-4"
      :class="{ 'px-3 py-2': embedded }"
    >
      <ui-status-bar v-if="hasStatus" class="min-w-0 flex-1">
        <span
          v-if="cut"
          class="rounded-full bg-warning/14 px-2 font-medium text-warning"
          v-tooltip="{
            title: $t('result.status.reception_stopped'),
            description: $t('result.status.received', {
              rows: formatRowCount(shown?.rowCount ?? 0, null),
            }),
          }"
        >
          {{ $t('result.status.truncated') }}
        </span>
        <span
          v-if="warningCount > 0"
          class="rounded-full bg-warning/14 px-2 font-medium text-warning"
        >
          {{ formatWarnings(warningCount) }}
        </span>
        <span v-if="summary !== null">{{ summary }}</span>
        <template v-if="showsGrid(tab)">
          <span v-if="tab.awaitedRows !== null" class="tabular-nums">
            {{ $t('result.status.loading', { rows: formatRowCount(tab.awaitedRows, shownCount) }) }}
          </span>
          <span v-if="tab.awaitedRows === null || keptCount !== null">
            {{ formatRowCount(shownCount, keptCount) }}
          </span>
        </template>
        <span v-if="execution !== null">
          {{ $t('result.status.execution', { duration: formatDuration(execution) }) }}
        </span>
        <span v-if="stage !== null">{{ stage }}</span>
        <template v-if="transfer !== null">
          <span>{{ $t('result.status.transfer', { duration: formatDuration(transfer) }) }}</span>
          <span>{{ $t('result.status.volume', { size: formatBytes(shownBytes) }) }}</span>
          <span v-if="shownMemory > 0">
            {{ $t('result.status.memory', { size: formatBytes(shownMemory) }) }}
          </span>
        </template>
        <span v-if="rate !== null">{{
          $t('result.status.rate', { size: formatBytes(rate) })
        }}</span>
        <span v-if="shown?.executedAt">{{ formatInstant(shown.executedAt) }}</span>
      </ui-status-bar>
      <slot name="status" />
    </div>
  </div>
</template>
