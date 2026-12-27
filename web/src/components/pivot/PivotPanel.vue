<!--
  Panel of the Pivoteur, under the results of an editor (`EditorView.vue`,
  F-01): a pivot table of the result shown (`shownResult`), after the filter
  of its grid (C-01). It follows the result tab shown, each tab keeping its
  own configuration (F-04), saved with the tab: it survives a page reload, a
  refresh, and a new run of the queries, which carries it over on the server
  (`tab_pivot.rs`). When the columns of the result change, the configuration
  follows them by name, and the elements of a lost column leave it
  (`fittedConfig`), which also drops the precision of a column that holds no
  dates any more. The columns of the result and the zones (`PivotSections.vue`),
  then the table (`PivotGrid.vue`), which takes the remaining width, with its
  status bar: rows taken into account, groups, duration of the computation
  (F-06), and a computation under way once it has lasted half a second. The
  widths of the sections are those of the tab shown.

  The engine runs in a Worker of the page (`pivotClient.ts`), one per
  result, while the panel is open; closed, the panel computes nothing and
  stops its Worker (F-02). During the reception, the rows are copied as they
  arrive, and the table follows them (F-07), as it does while the saved rows
  of a tab are read again after a reload: a computation starts once the
  previous one has ended, at most once per delay, then a last one at the end
  of the query, before the Worker is told that no row comes after. The status
  bar then says that the table is partial, and the list of a filter that it
  holds the values of the rows received.

  The foreign keys of the columns, for their default measure, come from the
  catalog of the connection, read while the panel is open, without waiting
  for it. Each change of the configuration or of the filter of the grid
  computes the table again; a filter of the panel leaves the grid as it is
  (F-20); a new name only changes its labels, a sort (C-11, C-13) lays the table
  out again, without computing any aggregate, and a width only draws it again:
  each table gives the position of the columns given a width. A table comes
  with the window of the area the grid draws (`drawn`): its values replace
  those of the previous table at once, without a blank. An error of
  calculation empties the table and shows the value in cause with its row; any
  other refusal of the engine shows its message above the table, which keeps its
  last computation (F-22); a Worker that stops is replaced at the next change. A
  result without columns, or in error, has nothing to analyse (F-08).

  The table reads the configuration without its hidden elements
  (`shownConfig`), and names them by their position among those shown: a sort
  or a width set on the table goes back to its element (`storedIndex`).
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, toRaw, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { updateResultPivot } from '@/api/editors'
import { errorMessage } from '@/api/errorMessage'
import { type Cell, type QueryResult, type QueryTab } from '@/api/querySession/state'
import { failed, shownResult } from '@/api/querySession/selectors'
import { formatRowCount } from '@/api/querySession/labels'
import { formatDuration, formatNumber } from '@/utils/format'

import { detectContent } from '@/components/result/contentKind'
import PanelHeader from '@/components/panel/PanelHeader.vue'
import PivotLayoutPopover from './PivotLayoutPopover.vue'
import PivotGrid from './PivotGrid.vue'
import PivotSections from './PivotSections.vue'
import { DEFAULT_REFRESH_MS, PivotClient, type PivotTable } from './pivotClient'
import { MOST_ABSENT } from './pivotEngine'
import {
  type DatePrecision,
  type PivotAxis,
  type PivotConfig,
  emptyConfig,
  fittedConfig,
  hasTable,
  isEmptyConfig,
  shownConfig,
  storedIndex,
} from './pivotConfig'
import { activeFilterPlace } from './config/filters'
import { elementLabel, zoneLabels } from './config/labels'
import {
  engineLayout,
  engineOrder,
  engineRequest,
  engineTargets,
  sameOrder,
  sameRequest,
  sameTableLayout,
} from './config/engine'
import { withColumnWidth, withLabelWidth, withLevelSort, withValueSort } from './config/layout'
import {
  type PivotArea,
  type PivotFailure,
  type PivotLayout,
  type PivotOrder,
  type PivotRequest,
  type PivotValueTarget,
  type PivotWindow,
  DEFAULT_CONCAT_MAX_BYTES,
  PivotError,
} from './pivotEngine'
import { targetKey } from './pivotWidths'
import { rowTest, sameColumns } from '@/components/result/resultGrid'
import { isForeignKey, useCatalogStore } from '@/stores/catalog'
import { useSettingsStore } from '@/stores/settings'
import { delayedFlag } from '@/utils/delayedFlag'
import { columnIcon } from '@/components/result/typeIcons'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiStatusBar from '@/components/ui/UiStatusBar.vue'
import { type Message, plain } from '@/api/messages'

const { t } = useI18n()

const props = defineProps<{
  /**
   * Result tab shown, absent without any tab.
   */
  tab: QueryTab | undefined
  /**
   * Is the panel open?
   */
  open: boolean
  /**
   * Connection of the editor.
   */
  connectionId: number
  /**
   * Id of the editor, whose console receives the queries of the catalog.
   */
  editorId: number
}>()

/**
 * Result shown in the tab.
 */
const result = computed(() => (props.tab ? shownResult(props.tab) : null))

/**
 * Has the result columns to analyse? Not without columns, nor in error
 * (F-08); a query stopped by the user gives the rows it received.
 */
const analysable = computed(
  () => props.tab !== undefined && !failed(props.tab) && (result.value?.columns.length ?? 0) > 0,
)

/**
 * Are the rows of the result still being received? The table follows them
 * (F-07); the result kept during a refresh is whole.
 */
const receiving = computed(() => props.tab?.result === result.value && !props.tab?.done)

/**
 * Result the Worker works on: that of the tab shown, whole or being
 * received, while the panel is open; `null` otherwise.
 */
const source = computed(() => (props.open && analysable.value ? result.value : null))

/**
 * Keeps a configuration in its tab, and saves it with the tab. A refused save
 * shows in the top bar (`sync.ts`); the tab keeps its configuration on the
 * page.
 *
 * @param tab Tab of the configuration.
 * @param columns Names of the columns of its result.
 * @param value Configuration.
 */
function keepConfig(tab: QueryTab, columns: string[], value: PivotConfig): void {
  tab.pivot = { fields: [...columns], config: value }
  updateResultPivot(tab.id, tab.pivot).catch(() => {})
}

// The columns of a result have changed: the configuration is fitted to them
// once and for all. A result without columns, or in error, leaves it as it
// is, for the next run.
watch(
  () => [props.tab, result.value?.columns, result.value?.columnTypes] as const,
  ([tab, columns, types]) => {
    if (
      tab !== undefined &&
      columns !== undefined &&
      columns.length > 0 &&
      !isEmptyConfig(tab.pivot.config) &&
      !sameColumns(tab.pivot.fields, columns)
    ) {
      keepConfig(tab, columns, fittedConfig(tab.pivot, columns, types ?? []))
    }
  },
  { immediate: true },
)

/**
 * Configuration without any element, without a tab or a result.
 */
const NO_CONFIG = emptyConfig()

/**
 * Configuration of the tab shown.
 */
const config = computed<PivotConfig>({
  get() {
    const tab = props.tab
    const shown = result.value
    return tab && shown ? fittedConfig(tab.pivot, shown.columns, shown.columnTypes) : NO_CONFIG
  },
  set(value) {
    if (props.tab && result.value) {
      keepConfig(props.tab, result.value.columns, value)
    }
  },
})

/**
 * Configuration the table reads: that of the tab shown, without its hidden
 * elements.
 */
const visibleConfig = computed(() => shownConfig(config.value))

/**
 * Settings of the user: the longest text of a `GROUP_CONCAT`, which the
 * request carries, and the delay between two computations during the
 * reception.
 */
const settings = useSettingsStore()

/**
 * Shortest delay between the starts of two computations of the table during
 * the reception, in milliseconds.
 */
const refreshMs = computed(() => settings.settings?.pivot_refresh_ms ?? DEFAULT_REFRESH_MS)

/**
 * Table to ask the engine for the configuration shown. The same object
 * while only the names change: the table is not computed again.
 */
const request = computed<PivotRequest>((previous) => {
  const maxBytes = settings.settings?.concat_max_bytes ?? DEFAULT_CONCAT_MAX_BYTES
  const next = engineRequest(visibleConfig.value, maxBytes, result.value?.columnTypes)
  return previous !== undefined && sameRequest(previous, next) ? previous : next
})

/**
 * Order of the table of the configuration shown. The same object while it
 * stays the same: a change of it lays the table out again, without computing
 * it.
 */
const order = computed<PivotOrder>((previous) => {
  const next = engineOrder(visibleConfig.value)
  return previous !== undefined && sameOrder(previous, next) ? previous : next
})

/**
 * Layout of the table of the configuration shown. The same object while it
 * stays the same: a change of it lays the table out again, without computing
 * it.
 */
const layout = computed<PivotLayout>((previous) => {
  const next = engineLayout(visibleConfig.value)
  return previous !== undefined && sameTableLayout(previous, next) ? previous : next
})

/**
 * Inverts the direction of a level.
 *
 * @param axis Axis of the level.
 * @param level Position of the level among those shown.
 */
function sortLevel(axis: PivotAxis, level: number): void {
  config.value = withLevelSort(config.value, axis, storedIndex(config.value, axis, level))
}

/**
 * Names the measure of a node by its position in its zone.
 *
 * @param target Node and measure, by its position among those shown.
 */
function storedTarget(target: PivotValueTarget): PivotValueTarget {
  return { ...target, measure: storedIndex(config.value, 'measures', target.measure) }
}

/**
 * Changes the sort of an axis by the values of a node of the other axis.
 *
 * @param axis Axis the values rank.
 * @param target
 *     Node and measure of the values, by its position among those shown; the columns rank by the
 *     first measure shown.
 */
function sortValues(axis: PivotAxis, target: PivotValueTarget): void {
  config.value = withValueSort(config.value, axis, axis === 'rows' ? storedTarget(target) : target)
}

/**
 * Gives a column of values a width, or its default width back.
 *
 * @param target Values of the node of the column, and its measure among those shown.
 * @param width Width, in steps of the spacing scale; `null` for the default width.
 */
function resizeColumn(target: PivotValueTarget, width: number | null): void {
  config.value = withColumnWidth(config.value, storedTarget(target), width)
}

/**
 * Gives the labels of the lines a width, or their default width back.
 *
 * @param level
 *     Level of the rows whose column it is, by its position among those shown; `null` for the
 *     labels in a single column.
 * @param width Width, in steps of the spacing scale; `null` for the default width.
 */
function resizeLabels(level: number | null, width: number | null): void {
  const stored = level === null ? null : storedIndex(config.value, 'rows', level)
  config.value = withLabelWidth(config.value, stored, width)
}

/**
 * Mark of the type of each column, as in the headers of the grid.
 */
const marks = computed(() => {
  const shown = result.value
  if (shown === null) {
    return []
  }
  // Read so that the contents are detected again when rows arrive.
  void shown.rowCount
  return shown.columns.map((_, column) => {
    const type = shown.columnTypes[column]
    if (type === undefined) {
      return undefined
    }
    const content = type.family === 'text' ? detectContent(toRaw(shown.rows), column) : null
    return columnIcon(type, content)
  })
})

const catalog = useCatalogStore()

// Without a catalog, a foreign key takes the measure of any other column.
watch(
  source,
  (shown) => {
    if (shown !== null) {
      catalog.load(props.connectionId, false, props.editorId).catch(() => {})
    }
  },
  { immediate: true },
)

/**
 * Is each column part of a foreign key of its table?
 */
const foreignKeys = computed(() => {
  const known = catalog.catalogOf(props.connectionId)
  return (result.value?.columnTypes ?? []).map((type) => isForeignKey(known, type.origin))
})

/**
 * Client of the Worker, and the result it holds.
 */
let client: PivotClient | null = null
let clientResult: QueryResult | null = null

/**
 * Filter of the grid sent last to the Worker, `''` for all the rows.
 */
let sentFilter: string | null = null

/**
 * Are the rows being copied into the Worker?
 */
const copying = ref(false)

/**
 * Is a table being computed?
 */
const computing = ref(false)

/**
 * Delay after which the status bar says that a table is being computed, in
 * milliseconds: a shorter computation shows nothing, so that the updates of
 * the reception do not blink.
 */
const COMPUTING_NOTICE_MS = 500

/**
 * Does the status bar say that a table is being computed? Once a computation
 * has lasted the delay.
 */
const computingShown = delayedFlag(computing, COMPUTING_NOTICE_MS)

/**
 * Table shown, with the request, the configuration and the layout it was
 * computed for, and the position of each column given a width, by its key
 * (`targetKey`).
 */
const shownTable = shallowRef<{
  table: PivotTable
  request: PivotRequest
  config: PivotConfig
  layout: PivotLayout
  positions: ReadonlyMap<string, number>
} | null>(null)

/**
 * Area the table shown draws, whose window comes with the next table; `null`
 * without a table shown.
 */
let drawn: PivotArea | null = null

/**
 * Keeps the area the table shown draws.
 *
 * @param area Area drawn.
 */
function keepDrawn(area: PivotArea): void {
  drawn = area
}

watch(shownTable, (shown) => {
  if (shown === null) {
    drawn = null
  }
})

/**
 * Message of the last refusal of the engine, `null` without one.
 */
const failure = ref<Message | null>(null)

/**
 * Number of the last computation asked: the answers of the earlier ones
 * are dropped.
 */
let computations = 0

/**
 * Start of the last computation, by `performance.now()`.
 */
let lastStart = -Infinity

/**
 * Does the table wait for a computation on the rows received since?
 */
let refreshAsked = false

/**
 * Timer of the computation planned for the rows received, `null` without one.
 */
let refreshTimer: ReturnType<typeof setTimeout> | null = null

/**
 * Forgets the computation planned for the rows received.
 */
function cancelRefresh(): void {
  if (refreshTimer !== null) {
    clearTimeout(refreshTimer)
    refreshTimer = null
  }
  refreshAsked = false
}

/**
 * Stops the Worker and forgets its table.
 */
function closeClient(): void {
  cancelRefresh()
  client?.close()
  client = null
  clientResult = null
  sentFilter = null
  copying.value = false
}

onBeforeUnmount(closeClient)

/**
 * Starts a Worker for a result, and copies its rows: all of them for a
 * complete result, those received so far otherwise.
 *
 * @param shown Result to copy.
 */
function startClient(shown: QueryResult): PivotClient {
  const started = PivotClient.start(shown)
  client = started
  clientResult = shown
  if (!receiving.value) {
    copying.value = true
    const copied = () => {
      if (client === started) {
        copying.value = false
      }
    }
    started.end().then(copied, copied)
  }
  return started
}

/**
 * Sends the filter of the grid, when it has changed.
 *
 * @param current Client of the Worker.
 */
function sendKept(current: PivotClient): void {
  const filter = props.tab?.filter
  const text = filter?.text.trim() ?? ''
  const key = text === '' ? '' : `${filter?.column ?? ''} ${filter?.text}`
  if (key !== sentFilter) {
    sentFilter = key
    current.setKept(filter ? rowTest(filter) : null)
  }
}

/**
 * Refusals that are errors of calculation: the table empties, its values being wrong.
 */
const CALCULATION_ERRORS = [
  'invalid_number',
  'too_large',
  'invalid_date',
  'classes',
  'overflow',
  'filter_overflow',
]

/**
 * Message of a refusal of the engine, in French.
 *
 * @param refusal Refusal of the engine.
 * @param refused Configuration refused.
 */
function refusalText(refusal: PivotFailure, refused: PivotConfig): string {
  const names = result.value?.columns ?? []
  const types = result.value?.columnTypes ?? []
  const column = refusal.column === undefined ? '?' : (names[refusal.column] ?? '?')
  const row = refusal.row === undefined ? '?' : formatNumber(refusal.row + 1)
  const rows = result.value === null ? [] : toRaw(result.value.rows)
  const value = rows[refusal.row ?? -1]?.[refusal.column ?? -1] ?? '?'
  const measure =
    refusal.measure === undefined
      ? '?'
      : elementLabel(refused, { zone: 'measures', index: refusal.measure }, names)
  const filter =
    refusal.filter === undefined
      ? '?'
      : elementLabel(refused, activeFilterPlace(refused, refusal.filter), names, types)
  switch (refusal.kind) {
    case 'invalid_number':
      return t('pivot.refusal.invalid_number', { value, row, column })
    case 'too_large':
      return t('pivot.refusal.too_large', { value, row, column })
    case 'invalid_date':
      return types[refusal.column ?? -1]?.family === 'time'
        ? t('pivot.refusal.invalid_time', { value, row, column })
        : t('pivot.refusal.invalid_date', { value, row, column })
    case 'classes':
      return t('pivot.refusal.classes', { column })
    case 'overflow':
      return t('pivot.refusal.overflow', { measure })
    case 'not_numeric':
      return t('pivot.refusal.not_numeric', { measure })
    case 'share':
      return t('pivot.refusal.share', { measure })
    case 'filter_overflow':
      return t('pivot.refusal.filter_overflow', { filter })
    case 'filter_not_numeric':
      return t('pivot.refusal.filter_not_numeric', { filter })
    case 'filter_operand':
      return t('pivot.refusal.filter_operand', { filter })
    case 'crash':
    case 'module':
      return t('pivot.refusal.crash', { detail: refusal.detail ?? refusal.kind })
    default:
      return t('pivot.refusal.default', { kind: refusal.kind })
  }
}

/**
 * Computes the table of the configuration shown.
 *
 * @param current Client of the Worker.
 */
async function compute(current: PivotClient): Promise<void> {
  const computation = ++computations
  const asked = request.value
  const named = visibleConfig.value
  const arranged = layout.value
  const targets = engineTargets(named)
  computing.value = true
  lastStart = performance.now()
  try {
    const table = await current.compute(asked, order.value, arranged, targets, drawn)
    if (computation === computations) {
      const positions = new Map(
        targets.flatMap((target, index): [string, number][] => {
          const position = table.positions[index]
          return position === null || position === undefined ? [] : [[targetKey(target), position]]
        }),
      )
      shownTable.value = { table, request: asked, config: named, layout: arranged, positions }
      failure.value = null
    }
  } catch (error) {
    if (computation === computations && current === client) {
      failure.value =
        error instanceof PivotError ? plain(refusalText(error.failure, named)) : errorMessage(error)
      if (error instanceof PivotError && CALCULATION_ERRORS.includes(error.failure.kind)) {
        shownTable.value = null
      }
      if (error instanceof PivotError && ['crash', 'module'].includes(error.failure.kind)) {
        closeClient()
      }
    }
  } finally {
    if (computation === computations) {
      computing.value = false
      planRefresh()
    }
  }
}

/**
 * Plans the computation the rows received since ask for: once the
 * computation under way has ended, and not before the delay since the start
 * of the previous one.
 */
function planRefresh(): void {
  if (!refreshAsked || refreshTimer !== null || computing.value) {
    return
  }
  const wait = Math.max(0, lastStart + refreshMs.value - performance.now())
  refreshTimer = setTimeout(() => {
    refreshTimer = null
    // A computation asked meanwhile plans this one again once it has ended.
    if (refreshAsked && !computing.value && client !== null) {
      refreshAsked = false
      if (hasTable(visibleConfig.value)) {
        void compute(client)
      }
    }
  }, wait)
}

/**
 * Copies the rows received since the last copy, and asks for the table to
 * follow them.
 *
 * @param current Client of the Worker.
 */
function followRows(current: PivotClient): void {
  current.follow()
  refreshAsked = true
  planRefresh()
}

/**
 * Ends the reception: copies the last rows, computes the table a last time,
 * then tells the Worker that no row comes after.
 *
 * @param current Client of the Worker.
 */
function endReception(current: PivotClient): void {
  cancelRefresh()
  current.follow()
  const last = hasTable(visibleConfig.value) ? compute(current) : Promise.resolve()
  void last.then(() => current.end()).catch(() => undefined)
}

/**
 * Follows the result, the configuration and the filter of the grid: starts
 * the Worker of a new result, then computes the table.
 */
function update(): void {
  const shown = source.value
  if (shown !== clientResult || client === null) {
    closeClient()
    shownTable.value = null
    failure.value = null
    if (shown !== null) {
      startClient(shown)
    }
  }
  if (client === null || shown === null) {
    return
  }
  if (!hasTable(visibleConfig.value)) {
    computations++
    computing.value = false
    shownTable.value = null
    failure.value = null
    return
  }
  sendKept(client)
  void compute(client)
}

watch([source, request, order, layout, () => props.tab?.filter], update, { immediate: true })

watch(
  () => result.value?.rowCount,
  () => {
    if (client !== null && clientResult === result.value && receiving.value) {
      followRows(client)
    }
  },
)

watch(receiving, (now, before) => {
  if (before && !now && client !== null && clientResult === result.value) {
    endReception(client)
  }
})

/**
 * Reads the distinct values of a column of the result shown, or the periods of a precision of its
 * dates.
 *
 * @param column Index of the column.
 * @param precision What the column keeps of its dates.
 */
function readValues(column: number, precision: DatePrecision): Promise<Cell[]> {
  return client ? client.values(column, precision) : Promise.reject(new Error('No pivot engine'))
}

/**
 * Reads a window of the table shown.
 *
 * @param lines Lines, start included, end excluded.
 * @param columns Columns of values, start included, end excluded.
 */
function readWindow(lines: [number, number], columns: [number, number]): Promise<PivotWindow> {
  const shown = shownTable.value
  return client && shown
    ? client.window(shown.table.id, lines, columns)
    : Promise.reject(new Error('No pivot table'))
}

/**
 * Configuration that names the elements of the table shown: the one
 * shown, when only its names differ from that of the table.
 */
const tableConfig = computed(() => {
  const shown = shownTable.value
  return shown === null || shown.request === request.value ? visibleConfig.value : shown.config
})

/**
 * Labels of the measures and names of the levels of the table shown.
 */
const tableLabels = computed(() => {
  const names = result.value?.columns ?? []
  return {
    measures: zoneLabels(tableConfig.value, 'measures', names),
    rows: zoneLabels(tableConfig.value, 'rows', names),
    columns: zoneLabels(tableConfig.value, 'columns', names),
  }
})

/**
 * Rows taken into account, out of those the table is computed on when the
 * filter of the grid keeps only some of them; partial while rows are still
 * to come, out of those awaited when their number is known (rows of an
 * ended query still arriving).
 */
const rowsText = computed(() => {
  const table = shownTable.value?.table
  if (!table) {
    return ''
  }
  const total = table.received
  const text = formatRowCount(total, table.shape.rows === total ? null : table.shape.rows)
  const partial = receiving.value || total < (result.value?.rowCount ?? 0)
  if (!partial) {
    return text
  }
  const awaited = receiving.value ? (props.tab?.awaitedRows ?? null) : null
  return awaited === null
    ? t('pivot.panel.partial', { rows: text }, total)
    : t('pivot.panel.partial_of', { rows: text, awaited: formatNumber(awaited) }, total)
})

/**
 * Number of groups of the table shown.
 */
const groupsText = computed(() => {
  const groups = shownTable.value?.table.shape.groups ?? 0
  return t('pivot.panel.groups', { count: formatNumber(groups) }, groups)
})
</script>

<template>
  <section
    class="flex min-h-0 min-w-0 flex-1 flex-col gap-2 px-4 pt-3 pb-3"
    :aria-label="$t('pivot.title')"
    :inert="!open"
  >
    <panel-header :title="$t('pivot.title')">
      <template v-if="open && analysable" #actions>
        <pivot-layout-popover v-model:config="config" :names="result?.columns ?? []" />
      </template>
    </panel-header>
    <p
      v-if="!analysable"
      class="flex flex-1 items-center justify-center text-center text-fg-secondary"
    >
      {{ $t('pivot.panel.empty') }}
    </p>
    <!-- Its sections take the widths of each tab as they start. -->
    <pivot-sections
      v-else
      :key="tab?.id"
      v-model:config="config"
      :names="result?.columns ?? []"
      :types="result?.columnTypes ?? []"
      :marks="marks"
      :foreign-keys="foreignKeys"
      :read-values="readValues"
      :receiving="receiving"
    >
      <div class="flex min-h-0 min-w-0 flex-1 flex-col gap-3">
        <ui-message v-if="failure" tone="error" :message="failure" />
        <pivot-grid
          v-if="shownTable"
          :table="shownTable.table.id"
          :shape="shownTable.table.shape"
          :first="shownTable.table.window"
          :lengths="shownTable.table.lengths"
          :measure-labels="tableLabels.measures"
          :row-names="tableLabels.rows"
          :column-names="tableLabels.columns"
          :order="order"
          :layout="shownTable.layout"
          :repeat-labels="config.repeat_labels === true"
          :column-widths="tableConfig.column_widths ?? []"
          :positions="shownTable.positions"
          :labels-width="tableConfig.labels_width"
          :level-widths="tableConfig.rows.map((level) => level.width)"
          :read="readWindow"
          @sort-level="sortLevel"
          @sort-values="sortValues"
          @resize-column="resizeColumn"
          @resize-labels="resizeLabels"
          @drawn="keepDrawn"
        />
        <p
          v-else-if="!hasTable(config)"
          class="flex flex-1 items-center justify-center text-center text-balance text-fg-secondary"
        >
          {{ $t('pivot.panel.drag') }}
        </p>
        <p
          v-else-if="!hasTable(visibleConfig)"
          class="flex flex-1 items-center justify-center text-center text-balance text-fg-secondary"
        >
          {{ $t('pivot.panel.hidden') }}
        </p>
        <div v-else class="flex-1" />
        <ui-status-bar role="status">
          <span v-if="copying">{{ $t('pivot.panel.copying') }}</span>
          <span v-else-if="computingShown">{{ $t('pivot.panel.computing') }}</span>
          <template v-if="shownTable">
            <span>{{ rowsText }}</span>
            <span>{{ groupsText }}</span>
            <span v-if="shownTable.table.shape.unfilled" class="text-warning">
              {{ $t('pivot.panel.unfilled', { most: formatNumber(MOST_ABSENT) }) }}
            </span>
            <span>
              {{
                $t('pivot.panel.computed_in', {
                  duration: formatDuration(shownTable.table.durationMs),
                })
              }}
            </span>
          </template>
        </ui-status-bar>
      </div>
    </pivot-sections>
  </section>
</template>
