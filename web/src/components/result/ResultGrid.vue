<!--
  Compact result grid.

  - Sort: ▲▼ button of the header (ascending, descending, none).
  - User filter: the grid shows the rows that the filter it receives keeps
    (`filter`); its form and its button belong to the result tab
    (`ResultFilter.vue`, `ResultTabActions.vue`).
  - Kept rows: the grid exposes how many rows the filter keeps
    (`keptCount`), which the result tab shows in its status bar.
  - Data explorer: the grid on screen (`displayed`) gives the explorer of
    its document (`DOCUMENT_EXPLORER`) the selected values of a
    JSON or XML column (`explorer` store): a column of type `JSON`, or a
    text column that holds JSON or XML. The explorer opens from the activity
    bar.
  - Row numbers: they stay visible on the left when the grid scrolls
    sideways, as the header stays on top. Their column looks like the gutter
    of the SQL editor (code font, size, padding, alignment) and takes the
    width of the largest number.
  - Selection: click on a cell, on a row number or on a column name;
    Shift+click extends, Ctrl+click adds, or unselects when it starts on a
    selected cell, Alt+click toggles the state of the cells; dragging extends
    too, with the same effect (on the row numbers, dragging selects a group
    of rows). A click on the top left corner selects everything, Alt+click
    on it inverts the selection (everything without one, nothing when
    everything is selected). A column header, or a row number, shows as
    selected when its whole column, or its whole row, is.
  - Copy: Ctrl+C copies the selection with the column names on the first
    line (a profile setting may remove them), a single cell as its value
    alone. Ctrl+A selects everything, Escape clears the selection.
  - Download: the grid exposes the size of its selection (`selectedSize`),
    whether its selected rows are all selected on the same columns
    (`selectedFull`, for the `IN` clause), and the part to download
    (`exportFrame`): the selection, or the whole view without one, in the
    displayed order.
  - Width: dragging the right edge of a header changes the width of the
    column; a double click on this edge fits it to its longest value (with a
    cap), a second one gives back its estimated width. A text too long is
    truncated (…): widening its column shows it in full.
  - Order: dragging a column name moves it. Selection and copy follow the
    displayed order; sort, user filter and widths stay attached to the column.
  - Saved layout: widths, order, sort and scroll go to the tab
    (`v-model:layout`), which saves them (`gridDisplay.ts`). The grid opens
    with them on the columns they were made on: after a page reload, and in
    the tab of the same query run again; other columns start from the
    estimated widths, the order of the `SELECT`, no sort, the top left. The
    scroll comes back once the rows that reach it are there, unless the user
    moves first.
  - Alignment: numbers, dates and times on the right, after the type
    announced by the server.
  - Types: each header shows the icon of the family of its column's type
    (`typeIcons.ts`); the native name of the type (`VARCHAR(20)`,
    `DECIMAL(10,2)`...) shows on hover. A text column that holds JSON or XML
    shows the icon of this format (`contentKind.ts`).
  - Links: in a column of web addresses, each address is a link, preceded
    by an external link icon and opened in a new tab.

  Only the visible rows exist in the page (virtual scrolling): the grid
  places them itself, as all its rows have the same height (`drawnRange`),
  and stays smooth with a million rows, during their reception too. The
  logic (sort, user filter, selection, copy, rows to draw) is in
  `resultGrid.ts`.
-->
<script setup lang="ts">
import { ExternalLink } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  triggerRef,
  useTemplateRef,
  watch,
} from 'vue'

import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { Cell, UserFilter } from '@/api/querySession/state'
import { cssPixels, rootFontPixels } from '@/utils/cssLength'
import { type ExplorerContent, useExplorerStore } from '@/stores/explorer'
import { injectDocumentExplorer } from '@/components/explorer/documentExplorer'

import {
  type GridFrame,
  type SelectMode,
  type SortState,
  MIN_COLUMN_WIDTH,
  MOVE_THRESHOLD,
  LINE_BREAK_MARK,
  NULL_TEXT,
  dropPosition,
  emptySelection,
  estimatedWidth,
  fittedWidth,
  moveColumn,
  splitLines,
  hasSelection,
  isColumnSelected,
  isFixedLengthText,
  isRowSelected,
  isSelected,
  nextSort,
  resizedWidth,
  selectAll,
  invertAll,
  selectCell,
  selectColumn,
  selectRow,
  selectionFrame,
  selectionSize,
  selectionIsFull,
  selectionToText,
  selectedColumnCells,
  selectedRecords,
  createViewMemory,
  drawnRange,
  sameColumns,
  updateView,
  viewFrame,
} from './resultGrid'
import { startingLayout } from './gridDisplay'
import type { GridLayout } from '@/api/querySession/state'
import { type ContentKind, detectContent, isWebAddress } from './contentKind'
import { columnIcon } from './typeIcons'
import { notify } from '@/components/ui/toasts'
import { type Tooltip, vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Names of the columns.
   */
  columns: string[]
  /**
   * For each column, are its values right-aligned (numbers, dates and
   * times)?
   */
  rightAligned: boolean[]
  /**
   * Type of each column; empty if unknown (headers without a type).
   */
  columnTypes: ColumnTypeInfo[]
  /**
   * Rows of the result; the array can grow during the reception, without
   * being reactive: `rowCount` signals the new rows.
   */
  rows: Cell[][]
  /**
   * Number of rows received.
   */
  rowCount: number
  /**
   * Is the grid on screen (active result tab of the active editor)? Only
   * this grid feeds the data explorer.
   */
  displayed?: boolean
  /**
   * User filter: only the rows it keeps are shown.
   */
  filter: UserFilter
}>()

/**
 * Height of a row, in pixels, for virtual scrolling (`--grid-row-height` of
 * the theme): the grid turns its scroll position into the rows to draw
 * (`drawnRange`). The page places the rows and sizes the body with the
 * theme's variable itself, in CSS.
 *
 * Fixed size: the scroll position is in pixels, so this theme length is read
 * once (`docs/guides/DEVELOPER.md`, section "Lengths in pixels").
 */
const ROW_HEIGHT = cssPixels('--grid-row-height', 22)

const scroller = useTemplateRef<HTMLDivElement>('scroller')

const layout = defineModel<GridLayout | null>('layout', { default: null })

/**
 * State the grid opens with: the saved layout, if made on these columns.
 */
const starting = startingLayout(layout.value, props.columns)

const sort = ref<SortState | null>(starting.sort)
const selection = shallowRef(emptySelection())

/**
 * Mouse drag in progress: range of cells, or group of rows (started on a
 * row number); `null` without a drag.
 */
let dragging: 'cells' | 'rows' | null = null

/**
 * Gives the keyboard focus to the grid, so that Ctrl+C, Ctrl+A and Escape
 * apply to it. The selection clicks prevent the default behavior (selection
 * of the page's text), which would also have given this focus.
 */
function focusGrid(): void {
  scroller.value?.focus({ preventScroll: true })
}

/**
 * Starts a drag, which ends when the button is released.
 *
 * @param kind What the drag selects.
 */
function startDragging(kind: 'cells' | 'rows'): void {
  dragging = kind
  window.addEventListener('mouseup', () => (dragging = null), { once: true })
}

/**
 * Memory of the view, kept from one update to the next (see `updateView`).
 */
const viewMemory = createViewMemory()

/**
 * Rows examined per frame when the view is computed with a user filter or a
 * sort: bounded, so that a large result (a session resumed after a
 * reconnection, for example) does not freeze the interface. Without either,
 * examining a row costs only its addition to the view: the view takes all the
 * new rows at once, since each chunk costs an update of the grid and a drawing
 * (three per batch of rows, during the reception of a large result). Measured
 * on 2026-10-31 for 1 million rows: received in 10 to 12 s at once, 18 to 20 s
 * by chunks (`docs/reference/PERFORMANCES.md`, chapter 12).
 */
const VIEW_CHUNK = 2000

/**
 * View: indexes of the source rows, filtered and sorted. It covers the rows
 * examined so far, and grows in place (see `refreshView`).
 */
const view = shallowRef<number[]>([])

/**
 * Number of the last view computation: a newer one stops the previous.
 */
let viewRun = 0

/**
 * Waits for the next frame of the display.
 */
function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()))
}

/**
 * Computes the view of the rows: all at once without a user filter nor a sort,
 * otherwise one chunk per frame, the first chunk at once, then the others while
 * the browser draws. A newer computation (new rows, user filter or sort) stops
 * this one.
 */
async function refreshView(): Promise<void> {
  const run = ++viewRun
  const rows = props.rows
  // Without a filter nor a sort, the view takes all the new rows at once (see `VIEW_CHUNK`).
  const chunk =
    props.filter.text.trim() === '' && sort.value === null ? Number.POSITIVE_INFINITY : VIEW_CHUNK
  for (;;) {
    view.value = updateView(viewMemory, rows, props.filter, sort.value, chunk)
    // The same array grown in place (`updateView`): Vue does not see the change by itself.
    triggerRef(view)
    if (viewMemory.scanned >= rows.length || run !== viewRun) {
      return
    }
    await nextFrame()
  }
}

watch(() => [props.rows, props.rowCount, props.filter, sort.value], refreshView, {
  immediate: true,
})

onBeforeUnmount(() => {
  viewRun++
})

/**
 * Widths chosen with the mouse, by column index; the other columns keep
 * their estimated width.
 */
const resized = ref<Record<number, string>>(starting.widths)

// New columns: the saved layout if it was made on them, the defaults
// otherwise. The same columns again (a session resumed after a
// reconnection) keep everything, as chosen by the user.
watch(
  () => props.columns,
  (columns, previous) => {
    if (previous !== undefined && sameColumns(columns, previous)) {
      return
    }
    const next = startingLayout(layout.value, columns)
    resized.value = next.widths
    order.value = next.order
    sort.value = next.sort
    awaitScroll(next.scroll)
  },
)

/**
 * Display order: index in the `SELECT` of each displayed column. The
 * displayed positions serve the selection; the indexes of the `SELECT`
 * serve the sort, the user filter and the widths. The full export of the
 * result writes its columns in this order.
 */
const order = ref(starting.order)

/**
 * Estimated widths of the columns, on the header and the first rows.
 */
const estimated = computed(() => {
  // Read so that the widths recompute when new rows arrive.
  void props.rowCount
  return props.columns.map((_, column) => estimatedWidth(headerText(column), props.rows, column))
})

/**
 * Recognized content of each text column (JSON or XML), after its first
 * values; `null` for the other columns.
 */
const contentKinds = computed<(ContentKind | null)[]>(() => {
  // Read so that detection runs again when new rows arrive.
  void props.rowCount
  return props.columns.map((_, column) =>
    props.columnTypes[column]?.family === 'text' ? detectContent(props.rows, column) : null,
  )
})

/**
 * For each column, are its values shown in monospace (`CHAR`)?
 */
const monospaced = computed(() =>
  props.columns.map((_, column) => isFixedLengthText(props.columnTypes[column])),
)

/**
 * Mark of each column in its header (icon or text), absent without a type.
 */
const columnMarks = computed(() =>
  props.columns.map((_, column) => {
    const type = props.columnTypes[column]
    return type ? columnIcon(type, contentKinds.value[column] ?? null) : undefined
  }),
)

/**
 * Label of the recognized content of a column, for hovering its header.
 */
const CONTENT_LABELS: Record<ContentKind, () => string> = {
  json: () => t('result.grid.content.json'),
  xml: () => t('result.grid.content.xml'),
  url: () => t('result.grid.content.url'),
}

const { t } = useI18n()

/**
 * Hover text of a column header: name, native type and recognized content.
 *
 * @param column Index of the column.
 */
function headerTitle(column: number): Tooltip {
  const type = props.columnTypes[column]
  const content = contentKinds.value[column]
  const details = [type?.name, content ? CONTENT_LABELS[content]() : undefined].filter(Boolean)
  return {
    title: props.columns[column] ?? '',
    description:
      details.length > 0
        ? t('result.grid.drag_with', { details: details.join(', ') })
        : t('result.grid.drag'),
  }
}

/**
 * Text of a column header, to estimate its width: its name, plus the room
 * of the type mark (icon, or text such as "123").
 *
 * @param column Index of the column.
 */
function headerText(column: number): string {
  const name = props.columns[column] ?? ''
  const mark = columnMarks.value[column]
  if (mark === undefined) {
    return name
  }
  return `${name}${' '.repeat(typeof mark === 'string' ? mark.length + 1 : 2)}`
}

/**
 * Column template of the grid: row numbers, as wide as their content, then
 * each column, at its chosen or estimated width (CSS lengths relative to
 * the root or to the grid's font).
 */
const template = computed(() =>
  [
    'max-content',
    ...order.value.map(
      (column) => resized.value[column] ?? estimated.value[column] ?? MIN_COLUMN_WIDTH,
    ),
  ].join(' '),
)

/**
 * Number of digits of the largest row number: the row numbers and the
 * corner take its width (`--row-digits`), so that their column keeps the
 * same width in every row, as the gutter of CodeMirror does.
 */
const rowDigits = computed(() => String(props.rowCount).length)

/**
 * Resizing in progress: column, starting position of the pointer and
 * starting width.
 */
let resizing: { column: number; x: number; width: number; rootSize: number } | null = null

/**
 * Starts resizing a column; the pointer stays captured even outside the
 * handle.
 *
 * @param event Press on the handle.
 * @param column Index of the column.
 */
function onResizeStart(event: PointerEvent, column: number): void {
  const handle = event.currentTarget as HTMLElement
  handle.setPointerCapture(event.pointerId)
  // Fixed sizes: the pointer only gives pixels; the drag starts from the
  // width drawn, in pixels too, and the width it reaches converts into `rem`
  // with the root's font size (`docs/guides/DEVELOPER.md`, section "Lengths in pixels").
  const width = handle.parentElement?.getBoundingClientRect().width ?? 0
  resizing = { column, x: event.clientX, width, rootSize: rootFontPixels() }
}

/**
 * Follows the pointer during the resizing.
 *
 * @param event Pointer move.
 */
function onResizeMove(event: PointerEvent): void {
  if (resizing !== null) {
    resized.value = {
      ...resized.value,
      [resizing.column]: resizedWidth(
        resizing.width,
        event.clientX - resizing.x,
        resizing.rootSize,
      ),
    }
  }
}

/**
 * Ends the resizing.
 */
function onResizeEnd(): void {
  resizing = null
}

/**
 * Fits a column to its longest value, within a cap; if it already is, gives
 * back its estimated width.
 *
 * @param column Index of the column.
 */
function fitWidth(column: number): void {
  const width = fittedWidth(headerText(column), props.rows, column)
  if (resized.value[column] === width) {
    const others = { ...resized.value }
    delete others[column]
    resized.value = others
  } else {
    resized.value = { ...resized.value, [column]: width }
  }
}

/**
 * Rows drawn beyond each edge of the visible area.
 */
const OVERSCAN = 20

/**
 * Scroll position of the grid, in pixels.
 */
const scrollTop = ref(0)

/**
 * Horizontal scroll position of the grid, in pixels.
 */
const scrollLeft = ref(0)

/**
 * Saved scroll still to give back: the rows that reach it may not be there
 * yet. `null` once given back, or once the user scrolls, clicks or types.
 */
let awaitedScroll: { top: number; left: number } | null = null

/**
 * Waits for the rows that reach a saved scroll, to give it back.
 *
 * @param scroll Saved scroll; top left: nothing to wait for.
 */
function awaitScroll(scroll: { top: number; left: number }): void {
  awaitedScroll = scroll.top > 0 || scroll.left > 0 ? { ...scroll } : null
  restoreScroll()
}

/**
 * Gives back the saved scroll, as far as the rows there allow.
 */
function restoreScroll(): void {
  const element = scroller.value
  if (awaitedScroll === null || !element) {
    return
  }
  element.scrollTop = awaitedScroll.top
  element.scrollLeft = awaitedScroll.left
  if (
    Math.abs(element.scrollTop - awaitedScroll.top) < 1 &&
    Math.abs(element.scrollLeft - awaitedScroll.left) < 1
  ) {
    awaitedScroll = null
  }
}

/**
 * The user moves in the grid: the saved scroll is no longer given back.
 */
function stopRestoring(): void {
  awaitedScroll = null
}

/**
 * Height of the visible area of the grid, in pixels.
 */
const viewportHeight = ref(0)

/**
 * Follows the scroll position of the grid.
 */
function onScroll(): void {
  scrollTop.value = scroller.value?.scrollTop ?? 0
  scrollLeft.value = scroller.value?.scrollLeft ?? 0
}

/**
 * Follows the height of the visible area: window resized, panel of the
 * results moved.
 */
let resizeObserver: ResizeObserver | null = null

/**
 * Height of the horizontal scrollbar, in pixels, 0 without one: a height given
 * as a number of rows adds it (`--scrollbar-height`).
 */
const scrollbarHeight = ref(0)

onMounted(() => {
  resizeObserver = new ResizeObserver(() => {
    viewportHeight.value = scroller.value?.clientHeight ?? 0
    scrollbarHeight.value = (scroller.value?.offsetHeight ?? 0) - viewportHeight.value
  })
  if (scroller.value) {
    resizeObserver.observe(scroller.value)
  }
  awaitScroll(starting.scroll)
})

onBeforeUnmount(() => resizeObserver?.disconnect())

/**
 * Positions in the view of the rows drawn. The grid places them itself, at a
 * cost that does not depend on the number of rows: a virtualizer of rows of
 * any height made the reception of a large result quadratic (`drawnRange`).
 */
const drawnRows = computed(() => {
  const { start, end } = drawnRange(
    scrollTop.value,
    viewportHeight.value,
    ROW_HEIGHT,
    view.value.length,
    OVERSCAN,
  )
  return Array.from({ length: end - start }, (_, offset) => start + offset)
})

// Layout dropped by the reset of the editor: the defaults come back, at the
// top left. The grid itself always gives a layout.
watch(layout, (value) => {
  if (value === null) {
    const next = startingLayout(null, props.columns)
    resized.value = next.widths
    order.value = next.order
    sort.value = next.sort
    awaitedScroll = null
    scroller.value?.scrollTo({ top: 0, left: 0 })
  }
})

// Rows arrived, grid shown or widened: the saved scroll may be reached.
watch([() => view.value.length, viewportHeight, template], restoreScroll, { flush: 'post' })

// Widths, order, sort or scroll changed: the tab saves the new layout. A
// scroll still awaited is saved as it was, not where the grid stands.
watch([resized, order, sort, scrollTop, scrollLeft], () => {
  layout.value = {
    columns: [...props.columns],
    widths: props.columns.map((_, column) => resized.value[column] ?? null),
    order: [...order.value],
    sort: sort.value === null ? null : { ...sort.value },
    scroll_top: awaitedScroll?.top ?? scrollTop.value,
    scroll_left: awaitedScroll?.left ?? scrollLeft.value,
  }
})

// Sort or user filter changed: the positions change, the selection no longer makes sense.
watch([() => props.filter, sort], () => {
  selection.value = emptySelection()
})

/**
 * Selection mode after the keys held during the click: Shift extends, Alt
 * toggles, Ctrl (Cmd on macOS) unselects when the click starts on a selected
 * cell and adds otherwise, as in a spreadsheet.
 *
 * @param event Click.
 * @param row View row of the cell where the click starts.
 * @param column Column of the cell where the click starts.
 */
function modeOf(event: MouseEvent, row: number, column: number): SelectMode {
  if (event.shiftKey) {
    return 'extend'
  }
  if (event.altKey) {
    return 'toggle'
  }
  if (event.ctrlKey || event.metaKey) {
    return isSelected(selection.value, row, column) ? 'remove' : 'add'
  }
  return 'replace'
}

/**
 * Start of a cell selection (and of a possible drag).
 */
function onCellDown(event: MouseEvent, row: number, column: number): void {
  selection.value = selectCell(selection.value, row, column, modeOf(event, row, column))
  focusGrid()
  startDragging('cells')
}

/**
 * Drag over a cell: the range extends up to it, or the group of rows up to
 * its row.
 */
function onCellEnter(row: number, column: number): void {
  if (dragging === 'cells') {
    selection.value = selectCell(selection.value, row, column, 'extend')
  } else if (dragging === 'rows') {
    onRowEnter(row)
  }
}

/**
 * Click on a row number: selection of the whole row, and start of a
 * possible drag over other rows.
 */
function onRowHeader(event: MouseEvent, row: number): void {
  selection.value = selectRow(selection.value, row, props.columns.length, modeOf(event, row, 0))
  focusGrid()
  startDragging('rows')
}

/**
 * Drag over a row number: the group of rows extends up to it.
 */
function onRowEnter(row: number): void {
  if (dragging === 'rows') {
    selection.value = selectRow(selection.value, row, props.columns.length, 'extend')
  }
}

/**
 * Column move in progress: displayed position of the grabbed column,
 * starting abscissa of the pointer, and has the drag passed the threshold?
 */
let moving: { from: number; x: number; started: boolean } | null = null

/**
 * Position where the moved column would be inserted, `null` outside a move.
 */
const dropAt = ref<number | null>(null)

/**
 * Press on a column name: selection of the whole column, and start of a
 * possible move.
 *
 * @param event Press on the name.
 * @param position Displayed position of the column.
 */
function onColumnHeader(event: PointerEvent, position: number): void {
  selection.value = selectColumn(
    selection.value,
    position,
    view.value.length,
    modeOf(event, 0, position),
  )
  focusGrid()
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  moving = { from: position, x: event.clientX, started: false }
}

/**
 * Follows the pointer during a column move.
 *
 * @param event Pointer move.
 */
function onColumnMove(event: PointerEvent): void {
  if (moving === null) {
    return
  }
  moving.started ||= Math.abs(event.clientX - moving.x) > MOVE_THRESHOLD
  if (moving.started) {
    dropAt.value = dropPosition(headerCenters(), event.clientX)
  }
}

/**
 * Release: the column takes its new place and stays selected.
 */
function onColumnDrop(): void {
  if (moving?.started && dropAt.value !== null) {
    const moved = moveColumn(order.value, moving.from, dropAt.value)
    order.value = moved.order
    selection.value = selectColumn(emptySelection(), moved.position, view.value.length, 'replace')
  }
  moving = null
  dropAt.value = null
}

/**
 * Abscissa of the middle of each displayed column header, from left to right.
 */
function headerCenters(): number[] {
  const headers = scroller.value?.querySelectorAll('.grid-column-header') ?? []
  return Array.from(headers, (header) => {
    const rect = header.getBoundingClientRect()
    return rect.left + rect.width / 2
  })
}

/**
 * Cell of a view row.
 *
 * @param row Position of the row in the view.
 * @param column Index of the column in the `SELECT`.
 */
function cellAt(row: number, column: number): Cell {
  const source = view.value[row]
  return source === undefined ? null : (props.rows[source]?.[column] ?? null)
}

/**
 * Changes the sort of a column: ascending, descending, none.
 */
function toggleSort(column: number): void {
  sort.value = nextSort(sort.value, column)
}

/**
 * Copies the selection to the clipboard.
 *
 * @param withHeaders
 *     Adds the column names on the first line, except for a single cell
 *     (`selectionToText`).
 */
async function copy(withHeaders: boolean): Promise<void> {
  if (!hasSelection(selection.value)) {
    return
  }
  const text = selectionToText(
    selection.value,
    view.value,
    props.rows,
    props.columns,
    withHeaders,
    order.value,
  )
  try {
    await navigator.clipboard.writeText(text)
    notify(t('result.grid.copied'))
  } catch {
    notify(t('result.grid.copy_refused'), 'error')
  }
}

/**
 * Selects all the rows and all the columns (Ctrl+A, click on the corner).
 */
function selectEverything(): void {
  selection.value = selectAll(view.value.length, props.columns.length)
  focusGrid()
}

/**
 * Click on the corner: selects everything, or inverts the selection with
 * Alt.
 *
 * @param event Click.
 */
function onCornerDown(event: MouseEvent): void {
  if (event.altKey) {
    selection.value = invertAll(selection.value, view.value.length, props.columns.length)
    focusGrid()
  } else {
    selectEverything()
  }
}

/**
 * Keyboard shortcuts of the grid.
 */
function onKeydown(event: KeyboardEvent): void {
  const command = event.ctrlKey || event.metaKey
  if (command && event.key.toLowerCase() === 'c') {
    event.preventDefault()
    // With the headers, always for now: a setting of the user's profile may
    // remove them.
    void copy(true)
  } else if (command && event.key.toLowerCase() === 'a') {
    event.preventDefault()
    selectEverything()
  } else if (event.key === 'Escape') {
    selection.value = emptySelection()
  }
}

const explorer = useExplorerStore()

/**
 * Data explorer of the grid's document, which it gives its selection to.
 */
const { documentId, open: explorerOpen, source: explorerSource } = injectDocumentExplorer()

/**
 * Identity of the grid with the data explorer.
 */
const gridId = Symbol('result grid')

/**
 * What the selection gives the data explorer.
 */
function explorerContent(): ExplorerContent {
  const selected = selectedColumnCells(selection.value, view.value, props.rows, order.value)
  if (selected === null) {
    return { state: 'none' }
  }
  if (selected !== 'several') {
    const kind =
      props.columnTypes[selected.column]?.family === 'json'
        ? 'json'
        : contentKinds.value[selected.column]
    if (kind === 'json' || kind === 'xml') {
      const column = props.columns[selected.column] ?? ''
      return { state: 'values', column, kind, cells: selected.cells }
    }
  }
  return {
    state: 'records',
    columns: selected === 'several' ? (selectionSize(selection.value)?.columns ?? 0) : 1,
    records: selectedRecords(selection.value, view.value, props.rows, order.value, props.columns),
  }
}

// The grid on screen keeps the open explorer of its document up to date:
// selection, new rows (a sorted view moves them), detected content. Off
// screen, it withdraws.
watch(
  [() => props.displayed, explorerOpen, () => explorerSource?.(), selection, view, contentKinds],
  () => {
    if (!props.displayed) {
      explorer.release(documentId, gridId)
    } else if (explorerOpen()) {
      explorer.show(documentId, gridId, explorerContent(), explorerSource?.())
    }
  },
  { immediate: true },
)

onBeforeUnmount(() => explorer.release(documentId, gridId))

/**
 * Number of rows the user filter keeps, among those examined so far.
 */
const keptCount = computed(() => view.value.length)

/**
 * Number of rows and columns the selection touches, for the export menu;
 * `null` without a selection.
 */
const selectedSize = computed(() => selectionSize(selection.value))

/**
 * Are the selected rows all selected on the same columns? The `IN` clause
 * of the export menu needs it; `false` without a selection.
 */
const selectedFull = computed(() => selectionIsFull(selection.value))

/**
 * Is each displayed column selected as a whole, by position? Its header then
 * shows as selected.
 */
const columnHeaderSelected = computed(() =>
  order.value.map((_, position) => isColumnSelected(selection.value, position, view.value.length)),
)

/**
 * Part of the grid to download: the selection, or the whole view without
 * one. The view of a large result is computed over several frames
 * (`refreshView`): the frame waits for its end.
 */
async function exportFrame(): Promise<GridFrame> {
  while (viewMemory.scanned < props.rows.length) {
    await nextFrame()
  }
  return hasSelection(selection.value)
    ? selectionFrame(selection.value, view.value, order.value)
    : viewFrame(view.value, order.value)
}

defineExpose({ keptCount, selectedSize, selectedFull, exportFrame, order })
</script>

<template>
  <div
    ref="scroller"
    class="grid-scroller"
    :style="{ '--row-digits': rowDigits, '--scrollbar-height': `${scrollbarHeight}px` }"
    tabindex="0"
    @keydown="onKeydown"
    @keydown.capture="stopRestoring"
    @pointerdown.capture="stopRestoring"
    @wheel.passive="stopRestoring"
    @scroll.passive="onScroll"
  >
    <div class="grid-row grid-header" :style="{ gridTemplateColumns: template }">
      <div
        class="grid-corner"
        v-tooltip="{
          title: $t('result.grid.select_all.title'),
          description: $t('result.grid.select_all.description'),
        }"
        @mousedown.prevent="onCornerDown"
      />
      <div
        v-for="(column, position) in order"
        :key="column"
        class="grid-column-header"
        :class="{
          selected: columnHeaderSelected[position],
          'drop-before': dropAt === position,
          'drop-after': dropAt === order.length && position === order.length - 1,
        }"
      >
        <span
          class="grid-column-name"
          v-tooltip="headerTitle(column)"
          @pointerdown.prevent="onColumnHeader($event, position)"
          @pointermove="onColumnMove"
          @pointerup="onColumnDrop"
          @pointercancel="onColumnDrop"
        >
          <template v-if="columnMarks[column]">
            <span
              v-if="typeof columnMarks[column] === 'string'"
              class="grid-type-glyph"
              aria-hidden="true"
            >
              {{ columnMarks[column] }}
            </span>
            <component :is="columnMarks[column]" v-else class="grid-type-icon" aria-hidden="true" />
          </template>
          <span class="grid-column-label">{{ columns[column] }}</span>
        </span>
        <button
          class="grid-sort"
          type="button"
          v-tooltip="$t('result.grid.sort', { column: columns[column] })"
          @click="toggleSort(column)"
        >
          {{ sort?.column === column ? (sort.direction === 'asc' ? '▲' : '▼') : '⇅' }}
        </button>
        <div
          class="grid-resizer"
          v-tooltip="{
            title: $t('result.grid.resize.title'),
            description: $t('result.grid.resize.description'),
          }"
          @pointerdown.stop.prevent="onResizeStart($event, column)"
          @pointermove="onResizeMove"
          @pointerup="onResizeEnd"
          @pointercancel="onResizeEnd"
          @dblclick="fitWidth(column)"
        />
      </div>
    </div>

    <div class="grid-body" :style="{ blockSize: `calc(var(--grid-row-height) * ${view.length})` }">
      <div
        v-for="index in drawnRows"
        :key="index"
        class="grid-row"
        :style="{
          gridTemplateColumns: template,
          transform: `translateY(calc(var(--grid-row-height) * ${index}))`,
        }"
      >
        <div
          class="grid-row-header"
          :class="{ selected: isRowSelected(selection, index, order.length) }"
          @mousedown.prevent="onRowHeader($event, index)"
          @mouseenter="onRowEnter(index)"
        >
          {{ index + 1 }}
        </div>
        <div
          v-for="(column, position) in order"
          :key="column"
          class="grid-cell"
          :class="{
            null: cellAt(index, column) === null,
            right: rightAligned[column],
            mono: monospaced[column],
            selected: isSelected(selection, index, position),
          }"
          @mousedown.prevent="onCellDown($event, index, position)"
          @mouseenter="onCellEnter(index, position)"
        >
          <a
            v-if="contentKinds[column] === 'url' && isWebAddress(cellAt(index, column))"
            class="grid-link"
            :href="cellAt(index, column) ?? undefined"
            target="_blank"
            rel="noopener noreferrer"
            @mousedown.stop
            ><ExternalLink class="grid-link-icon" aria-hidden="true" /><span
              class="grid-link-text"
              >{{ cellAt(index, column) }}</span
            ></a
          >
          <template v-else-if="cellAt(index, column) === null">{{ NULL_TEXT }}</template>
          <template v-else
            ><template v-for="(line, part) in splitLines(cellAt(index, column) ?? '')" :key="part"
              ><span v-if="part > 0" class="line-break" aria-hidden="true">{{
                LINE_BREAK_MARK
              }}</span
              >{{ line }}</template
            ></template
          >
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

.grid-scroller {
  position: relative;
  /* Its layers (header, row numbers) stay inside: they covered the lower half
     of the line that resizes, above a grid in a notebook. */
  isolation: isolate;
  /* Safeguard: a scroll area taller than the window would draw all the rows
     and freeze the interface. */
  max-block-size: 100vh;
  overflow: auto;
  font-size: var(--text-base);
  user-select: none;

  /* In the tab of an editor, the grid fills the room, in a frame of its own.
     In a cell of a notebook (`frameless`), the cell frames it, and gives it
     its height. */
  &:not(.frameless) {
    flex: 1;
    border: var(--line-width) solid var(--color-line);
    border-radius: var(--radius-control);
  }

  &.frameless {
    @apply scrollbar-above-split;
  }
}

.grid-row {
  display: grid;
  block-size: var(--grid-row-height);
}

/*
 * Cells, headers and row numbers: the text is centered on its capitals
 * (`text-box`) in the middle of the row (`align-content` on a block).
 */
.grid-cell,
.grid-row-header,
.grid-column-name {
  align-content: center;
  text-box: trim-both cap alphabetic;
}

.grid-header {
  position: sticky;
  inset-block-start: 0;
  z-index: 1;
  inline-size: max-content;
  min-inline-size: 100%;
  background: var(--color-surface-raised);
}

.grid-body {
  position: relative;

  & .grid-row {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: 0;
    inline-size: max-content;
    min-inline-size: 100%;
  }
}

/* Row numbers and corner stay on the left when the grid scrolls sideways,
   above the cells and the headers (and their resize handles) that pass
   under them. They look like the gutter of the SQL editor (`editorTheme.ts`):
   code font, its size, one unit on each side, on the right. Each one is as
   wide as the largest number (`--row-digits` digits of the code font, whose
   digits all have the width of `1ch`), and has room for `--gutter-digits`
   digits at least, like the editor's gutter: the column, as wide as its
   content, keeps the same width in every row. */
.grid-corner,
.grid-row-header {
  position: sticky;
  inset-inline-start: 0;
  z-index: 2;
  padding-inline: --spacing(1);
  border-inline-end: var(--line-width) solid var(--color-line);
  background: var(--color-surface-raised);
  color: var(--color-fg-faint);
  font-family: var(--font-mono);
  font-size: var(--gutter-font-size);
  text-align: end;
  inline-size: calc(
    max(var(--gutter-digits), var(--row-digits)) * 1ch + --spacing(3) + var(--line-width)
  );
}

.grid-row-header {
  cursor: e-resize;
}

.grid-corner {
  cursor: se-resize;
}

/* The first column is closed on the left by the border of the row numbers. */
.grid-corner + .grid-column-header,
.grid-row-header + .grid-cell {
  border-inline-start: none;
}

/* The bold goes on the headers, not on their row: the widths in `em` of the
   template are read with the row's font, which must be that of the body's
   rows for the columns to line up. */
.grid-column-header {
  position: relative;
  display: flex;
  min-inline-size: 0;
  border-inline-start: var(--line-width) solid var(--color-line);
  font-weight: 600;

  /* Only the last column carries a right border: the others are closed by
     the left border of their neighbour. */
  &:last-child {
    border-inline-end: var(--line-width) solid var(--color-line);
  }

  &.drop-before {
    box-shadow: inset var(--marker-width) 0 0 var(--color-primary);
  }

  &.drop-after {
    box-shadow: inset calc(-1 * var(--marker-width)) 0 0 var(--color-primary);
  }
}

/* Resize handle of a column: a box of no width against the inner edge of
   its header, where the line that closes the column starts (the left
   border of the next header, or the right border of the last one).
   As for a splitter (`split/SplitHandle.vue`), the band of the hover is the
   outline of a box that covers exactly the line: the browser rounds the
   width of an outline to whole pixels of the screen and draws it around
   the pixels of the line, so that the band keeps as many pixels on each
   side of it wherever the column ends. The handle cuts the outline at the
   ends of its header. */
.grid-resizer {
  position: absolute;
  inset-block: 0;
  inset-inline-start: 100%;
  z-index: 1;
  inline-size: 0;
  overflow-block: clip;
  cursor: col-resize;
  touch-action: none;

  &::before,
  &::after {
    position: absolute;
    inset-block: 0;
    content: '';
  }

  /* One step on each side of the line: a band of two steps, as thick as
     that of a splitter. */
  &::before {
    inset-inline-start: 0;
    inline-size: 0;
    border-inline-start: var(--line-width) solid transparent;
    outline: --spacing(1) solid transparent;
  }

  /* The width grabbed by the pointer, on both sides of the line. */
  &::after {
    inset-inline: calc(var(--resize-handle-width) / -2);
  }

  &:hover::before {
    border-color: var(--resize-hover);
    outline-color: var(--resize-hover);
  }
}

.grid-column-name {
  display: flex;
  flex: 1;
  gap: --spacing(1);
  min-inline-size: 0;
  padding-inline: --spacing(1);
  white-space: nowrap;
  cursor: grab;
}

/* Neutral icon of the type's family, before the name. */
.grid-type-icon {
  flex: none;
  align-self: center;
  inline-size: --spacing(4);
  block-size: --spacing(4);
  color: var(--color-fg-faint);
}

/* Text mark (123, .00), as tall as the icons. */
.grid-type-glyph {
  flex: none;
  align-content: center;
  color: var(--color-fg-faint);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  font-weight: 500;
  letter-spacing: var(--tracking-tighter);
  text-box: trim-both cap alphabetic;
}

/*
 * The name takes the whole height of the header and centers its capitals
 * there (`align-content`): cut to its cap height, it would lose its
 * descenders ("q", "_").
 */
.grid-column-label {
  flex: 0 1 auto;
  overflow: hidden;
  align-content: center;
  text-overflow: ellipsis;
  text-box: trim-both cap alphabetic;
}

.grid-sort {
  flex: none;
  padding-inline: --spacing(1);
  border: none;
  background: none;
  color: var(--color-fg-faint);
  font-size: var(--text-sm);
  cursor: pointer;

  &:hover {
    color: var(--color-fg-strong);
  }
}

.grid-cell {
  padding-inline: --spacing(1);
  overflow: hidden;
  border-block-end: var(--line-width) solid var(--color-line-faint);
  border-inline-start: var(--line-width) solid var(--color-line-faint);
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: cell;

  &:last-child {
    border-inline-end: var(--line-width) solid var(--color-line-faint);
  }

  &.right {
    text-align: end;
  }

  /* Fixed-length text (CHAR): codes and references, in monospace. */
  &.mono {
    font-family: var(--font-mono);
  }
}

/* Markers of the grid, NULL and line break of a value: in small capitals, more
   discreet than a value of the column. */
.grid-cell.null,
.line-break {
  color: var(--color-fg-faint);
  font-style: italic;
  font-variant-caps: all-small-caps;
}

.line-break {
  padding-inline: --spacing(1);
  /* The small capitals would shrink the arrow: it is drawn one step larger than the text. */
  font-variant-caps: normal;
  font-size: var(--text-lg);
  line-height: 1;
}

.selected {
  background: var(--selection);
}

/* A selected row number keeps its opaque background under the translucent
   selection: the cells that scroll sideways pass under it. */
.grid-row-header.selected {
  background: linear-gradient(var(--selection), var(--selection)) var(--color-surface-raised);
}

/* Web address of a column of links. */
/* Link: the icon, then the address, cut with an ellipsis when the column is
   too narrow. */
.grid-link {
  display: inline-flex;
  align-items: center;
  gap: --spacing(1);
  max-inline-size: 100%;
  vertical-align: top;
  color: var(--color-primary);
  text-decoration: none;
  cursor: pointer;

  &:hover {
    text-decoration: underline;
  }
}

/* External link icon, before the address. */
.grid-link-icon {
  flex-shrink: 0;
  inline-size: --spacing(4);
  block-size: --spacing(4);
}

.grid-link-text {
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
