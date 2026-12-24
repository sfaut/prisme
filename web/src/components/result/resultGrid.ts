/**
 * Logic of the result grid: sorting, filtering, selection, and the frames
 * that the copy and the export read.
 *
 * These functions do not depend on the display (see `ResultGrid.vue`). The
 * rows of the result are never copied: the sorted and filtered view is a
 * list of indexes into the original array.
 *
 * Vocabulary: a "view row" is a position in the displayed grid (after
 * sorting and filtering); a "source row" is a position in the result
 * received from the server.
 */

import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import type { Cell, UserFilter } from '@/api/querySession/state'

import type { DataCell } from '@/components/explorer/dataFormat'
import type { DataRecord } from '@/components/explorer/dataRecords'

/**
 * Direction of the sort.
 */
export type SortDirection = 'asc' | 'desc'

/**
 * Sort applied to the grid.
 */
export interface SortState {
  /**
   * Index of the sorted column.
   */
  column: number
  /**
   * Direction of the sort.
   */
  direction: SortDirection
}

/**
 * Rectangular range of cells, in view rows, bounds included.
 */
export interface CellRange {
  top: number
  bottom: number
  left: number
  right: number
  /**
   * What the range does to its cells, over the ranges before it: absent, it
   * selects them; `remove` unselects them (Ctrl+click on a selected cell);
   * `toggle` flips the state the previous ranges left them in (Alt+click).
   */
  effect?: RangeEffect
}

/**
 * Effect of a range other than selecting its cells (see `CellRange.effect`).
 */
export type RangeEffect = 'remove' | 'toggle'

/**
 * Position of a cell: view row and column.
 */
export interface CellPosition {
  row: number
  column: number
}

/**
 * Selection: one or more ranges, applied in their order, and the starting
 * cell of an extension (Shift+click).
 */
export interface GridSelection {
  ranges: CellRange[]
  anchor: CellPosition | null
}

/**
 * How a click changes the selection.
 *
 * - `replace`: simple click, the selection is replaced;
 * - `extend`: Shift+click, the last range extends up to the click;
 * - `add`: Ctrl+click on an unselected cell, a range is added to the previous ones;
 * - `remove`: Ctrl+click on a selected cell, a range unselects its cells;
 * - `toggle`: Alt+click, a range flips the state of its cells.
 *
 * A drag extends the range of its click, with the same effect: a toggle
 * flips the state the cells had before the drag.
 */
export type SelectMode = 'replace' | 'extend' | 'add' | 'remove' | 'toggle'

/**
 * Text shown for NULL in the grid.
 */
export const NULL_TEXT = 'NULL'

/**
 * Marker drawn in the grid at each line break of a value (`\r\n`, `\n` or
 * `\r`), which a cell shows on a single line.
 */
export const LINE_BREAK_MARK = '↵'

/**
 * Lines of a value, cut at its line breaks (`\r\n`, `\n` or `\r`): a single
 * one when it has no line break.
 *
 * @param text Value of a cell.
 */
export function splitLines(text: string): string[] {
  return /[\r\n]/.test(text) ? text.split(/\r\n|\n|\r/) : [text]
}

/**
 * Smallest width of a column, from the theme: enough to keep the sort
 * button and the start of the name.
 */
export const MIN_COLUMN_WIDTH = 'var(--grid-column-min-width)'

/**
 * Tells whether a column is fixed-length text (`CHAR`), shown in monospace:
 * these are usually codes or references, more readable character by
 * character. `VARCHAR` and `TEXT` keep the regular font.
 *
 * @param type Type of the column, absent if it is unknown.
 */
export function isFixedLengthText(type: ColumnTypeInfo | undefined): boolean {
  return type?.family === 'text' && /^CHAR\b/.test(type.name)
}

/**
 * Display order of the columns after a move.
 *
 * @param order Current order: index in the `SELECT` of each displayed column.
 * @param from Displayed position of the moved column.
 * @param to
 *     Insertion position, counted before removing the column (0: far left,
 *     `order.length`: far right).
 * @returns The new order, and the new position of the moved column.
 */
export function moveColumn(
  order: number[],
  from: number,
  to: number,
): { order: number[]; position: number } {
  const moved = order[from]
  if (moved === undefined) {
    return { order, position: from }
  }
  const position = to > from ? to - 1 : to
  const result = order.filter((_, index) => index !== from)
  result.splice(position, 0, moved)
  return { order: result, position }
}

/**
 * Distance to travel before a press on a column name (or on a result tab)
 * becomes a move, in pixels: a slightly shaky click stays a click.
 */
export const MOVE_THRESHOLD = 5

/**
 * Insertion position of a column dropped at the abscissa `x`: before the
 * first column whose middle is to the right of the pointer.
 *
 * @param centers Abscissa of the middle of each displayed header, from left to right.
 * @param x Abscissa of the pointer.
 */
export function dropPosition(centers: number[], x: number): number {
  const index = centers.findIndex((center) => x < center)
  return index < 0 ? centers.length : index
}

/**
 * Number of rows read to estimate the width of the columns.
 */
const WIDTH_SAMPLE = 200

/**
 * Room of the sort button of a header, in characters, added to its text to
 * estimate the width of its column.
 */
export const SORT_ROOM = 2

/**
 * Width of a column after its longest text, header (plus the room of the
 * sort button) and given rows: a CSS length that the browser computes, from
 * the average width of a character of the grid's font plus the room beside
 * the text, between the smallest width and a cap of the theme.
 *
 * @param name Name of the column.
 * @param rows Rows to measure.
 * @param column Index of the column.
 * @param max Variable of the theme that caps the width.
 */
function contentWidth(name: string, rows: Cell[][], column: number, max: string): string {
  let longest = name.length + SORT_ROOM
  for (const row of rows) {
    longest = Math.max(longest, (row[column] ?? NULL_TEXT).length)
  }
  return `clamp(${MIN_COLUMN_WIDTH}, calc(${longest} * var(--grid-char-width) + var(--grid-cell-room)), var(${max}))`
}

/**
 * Estimated width of a column, on the header and the first rows, capped so
 * that a single column does not take the whole screen.
 *
 * @param name Name of the column.
 * @param rows Rows of the result.
 * @param column Index of the column.
 */
export function estimatedWidth(name: string, rows: Cell[][], column: number): string {
  return contentWidth(name, rows.slice(0, WIDTH_SAMPLE), column, '--grid-estimated-max-width')
}

/**
 * Width fitted to the content of a column: its longest value over all the
 * received rows, with a higher cap than the estimate.
 *
 * @param name Name of the column.
 * @param rows Rows of the result.
 * @param column Index of the column.
 */
export function fittedWidth(name: string, rows: Cell[][], column: number): string {
  return contentWidth(name, rows, column, '--grid-fitted-max-width')
}

/**
 * Width of a column after dragging its right edge: a CSS length in `rem`,
 * so that it follows the root, not below the smallest width. The pointer
 * only gives pixels: the width it reaches converts here, with the root's
 * font size at the time of the drag.
 *
 * @param start Width of the column at the start of the drag, in pixels.
 * @param delta Horizontal move of the pointer, in pixels.
 * @param rootSize Font size of the root, in pixels: one `rem`.
 */
export function resizedWidth(start: number, delta: number, rootSize: number): string {
  const rem = Math.max(0, Math.round(start + delta)) / rootSize
  return `max(${MIN_COLUMN_WIDTH}, ${Number(rem.toFixed(4))}rem)`
}

/**
 * Pattern of a decimal number, to sort numbers by value.
 */
const NUMBER = /^-?\d+(\.\d+)?([eE][-+]?\d+)?$/

/**
 * Collator of the text sort, created once: `localeCompare` with options builds
 * a new collator on each call, which makes a sort of 100,000 rows ten times
 * slower.
 */
const TEXT_COLLATOR = new Intl.Collator(undefined, { numeric: true })

/**
 * Compares two cells for the ascending sort.
 *
 * NULL comes first, as in MySQL and MariaDB. Two numbers compare by value,
 * the rest as text, taking digits into account ("a2" before "a10").
 *
 * @param a First cell.
 * @param b Second cell.
 */
export function compareCells(a: Cell, b: Cell): number {
  if (a === null || b === null) {
    return a === b ? 0 : a === null ? -1 : 1
  }
  if (NUMBER.test(a) && NUMBER.test(b)) {
    return Number(a) - Number(b)
  }
  return TEXT_COLLATOR.compare(a, b)
}

/**
 * Computes the view: indexes of the source rows that pass the user filter, in the sort order.
 *
 * Without a sort, the order received from the server is kept. The sort is
 * stable: for equal values, the server's order is kept too.
 *
 * @param rows Rows of the result.
 * @param userFilter User filter.
 * @param sort Sort, `null` for none.
 */
export function visibleRows(
  rows: Cell[][],
  userFilter: UserFilter,
  sort: SortState | null,
): number[] {
  const needle = userFilter.text.trim().toLowerCase()
  const view: number[] = []
  rows.forEach((row, index) => {
    if (needle === '' || matches(row, needle, userFilter.column)) {
      view.push(index)
    }
  })
  if (sort) {
    const sign = sort.direction === 'asc' ? 1 : -1
    view.sort(
      (a, b) => sign * compareCells(rows[a]![sort.column] ?? null, rows[b]![sort.column] ?? null),
    )
  }
  return view
}

/**
 * Test of the rows a user filter keeps, as `visibleRows` applies it, for rows taken one by one.
 *
 * @param userFilter User filter.
 * @returns The test; `null` when the filter keeps every row.
 */
export function rowTest(userFilter: UserFilter): ((row: Cell[]) => boolean) | null {
  const needle = userFilter.text.trim().toLowerCase()
  return needle === '' ? null : (row) => matches(row, needle, userFilter.column)
}

/**
 * View kept from one update to the next, so that the rows received since are
 * added to it instead of sorting all the rows again (see `updateView`).
 */
export interface ViewMemory {
  /**
   * Rows the view was computed on: a new array (a new result) starts again.
   */
  rows: Cell[][] | null
  /**
   * Searched text the view was computed with, in lower case.
   */
  needle: string
  /**
   * Targeted column the view was computed with, `null` for the global filter.
   */
  column: number | null
  /**
   * Sort the view was computed with, `null` for none.
   */
  sort: SortState | null
  /**
   * Number of source rows already examined.
   */
  scanned: number
  /**
   * View of the examined rows, in the sort order.
   */
  view: number[]
}

/**
 * Empty memory: the first update computes the whole view.
 */
export function createViewMemory(): ViewMemory {
  return { rows: null, needle: '', column: null, sort: null, scanned: 0, view: [] }
}

/**
 * Rows to draw, by their positions in the view (virtual scrolling): those of
 * the visible area, at the scroll position, and `overscan` more beyond each
 * edge, so that a fast scroll shows no empty space before the next drawing.
 * The header of the grid takes the top of the visible area: the margins
 * cover it.
 *
 * All the rows of the grid have the same height: the rows to draw come from
 * two divisions of the scroll position, at a cost that does not depend on
 * the number of rows, and a reception that grows the view costs nothing here.
 * A virtualizer of rows of any height, such as `@tanstack/vue-virtual`, used
 * by the grid until 2026-10-31, computes again the position of every row
 * whenever their number changes: at each batch of a reception, a cost that
 * grows with the rows received, 7.6 s of the 32 s of work of the main thread
 * for 1 million rows (`docs/reference/PERFORMANCES.md`, chapter 12).
 *
 * @param scrollTop Scroll position of the grid, in pixels.
 * @param viewportHeight Height of the visible area, in pixels.
 * @param rowHeight Height of a row, in pixels.
 * @param count Number of rows of the view.
 * @param overscan Rows drawn beyond each edge of the visible area.
 * @returns
 *     Position of the first row to draw, and position after the last one;
 *     both are equal when there is nothing to draw (a view that shrank,
 *     until the scroll position follows it).
 */
export function drawnRange(
  scrollTop: number,
  viewportHeight: number,
  rowHeight: number,
  count: number,
  overscan: number,
): { start: number; end: number } {
  const end = Math.min(count, Math.ceil((scrollTop + viewportHeight) / rowHeight) + overscan)
  const start = Math.min(end, Math.max(0, Math.floor(scrollTop / rowHeight) - overscan))
  return { start, end }
}

/**
 * Tells whether two results have the same columns, with the same names in the
 * same order.
 *
 * @param a Names of the columns of a result.
 * @param b Names of the columns of another result.
 */
export function sameColumns(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((name, index) => name === b[index])
}

/**
 * Updates the view after rows were received. Only the rows added since the
 * last update are filtered and sorted, then merged into the view: a sort of
 * 50 000 rows takes about 0.2 s, and the rows arrive in batches, applied
 * every 100 ms (`querySession.ts`).
 *
 * The result is the one `visibleRows` gives on the whole array, as long as
 * the comparison is consistent. A new array, a new user filter or a new sort
 * starts again from the first row.
 *
 * A call examines at most `chunk` rows, so that a large result can be viewed
 * over several calls, between two frames of the display. Until the last
 * call, the view covers only the rows examined so far (`memory.scanned`
 * tells how many).
 *
 * @param memory Memory of the previous update, updated in place.
 * @param rows Rows of the result.
 * @param userFilter User filter.
 * @param sort Sort, `null` for none.
 * @param chunk Maximum number of rows examined by this call.
 * @returns
 *     The view of the memory: grown in place by a call without a sort, a new
 *     array when the view starts again or merges a sorted chunk. The caller
 *     tells Vue of the change (`triggerRef`). A copy at each call costs the
 *     whole view at each batch of a reception: 0.7 s of the main thread for
 *     1 million rows, measured on 2026-10-31 (`docs/reference/PERFORMANCES.md`,
 *     chapter 12).
 */
export function updateView(
  memory: ViewMemory,
  rows: Cell[][],
  userFilter: UserFilter,
  sort: SortState | null,
  chunk: number = Number.POSITIVE_INFINITY,
): number[] {
  const needle = userFilter.text.trim().toLowerCase()
  const sameQuery =
    memory.rows === rows &&
    memory.needle === needle &&
    memory.column === userFilter.column &&
    memory.sort?.column === sort?.column &&
    memory.sort?.direction === sort?.direction
  if (!sameQuery || rows.length < memory.scanned) {
    Object.assign(memory, { rows, needle, column: userFilter.column, sort, scanned: 0, view: [] })
  }

  const end = Math.min(rows.length, memory.scanned + chunk)
  const added: number[] = []
  for (let index = memory.scanned; index < end; index++) {
    if (needle === '' || matches(rows[index]!, needle, userFilter.column)) {
      added.push(index)
    }
  }
  memory.scanned = end

  if (sort) {
    const sign = sort.direction === 'asc' ? 1 : -1
    const order = (a: number, b: number) =>
      sign * compareCells(rows[a]![sort.column] ?? null, rows[b]![sort.column] ?? null)
    added.sort(order)
    memory.view = mergeSorted(memory.view, added, order)
  } else {
    for (const index of added) {
      memory.view.push(index)
    }
  }
  return memory.view
}

/**
 * Merges two lists sorted by `order`. On equal keys, the element of `first`
 * comes first: `first` holds the earlier rows, so the sort stays stable.
 *
 * @param first Sorted list of the earlier rows.
 * @param second Sorted list of the rows received since.
 * @param order Comparison of two source rows.
 */
function mergeSorted(
  first: number[],
  second: number[],
  order: (a: number, b: number) => number,
): number[] {
  const merged: number[] = []
  let i = 0
  let j = 0
  while (i < first.length && j < second.length) {
    if (order(second[j]!, first[i]!) < 0) {
      merged.push(second[j++]!)
    } else {
      merged.push(first[i++]!)
    }
  }
  for (; i < first.length; i++) {
    merged.push(first[i]!)
  }
  for (; j < second.length; j++) {
    merged.push(second[j]!)
  }
  return merged
}

/**
 * Tells whether a row contains the searched text, in one column or in all.
 *
 * @param row Row.
 * @param needle Searched text, in lower case.
 * @param column Column, or `null` for all.
 */
function matches(row: Cell[], needle: string, column: number | null): boolean {
  const cells = column === null ? row : [row[column] ?? null]
  return cells.some((cell) => (cell ?? NULL_TEXT).toLowerCase().includes(needle))
}

/**
 * Next sort after a click on a column header: ascending, then descending, then none.
 *
 * @param current Current sort.
 * @param column Clicked column.
 */
export function nextSort(current: SortState | null, column: number): SortState | null {
  if (current?.column !== column) {
    return { column, direction: 'asc' }
  }
  return current.direction === 'asc' ? { column, direction: 'desc' } : null
}

/**
 * Empty selection.
 */
export function emptySelection(): GridSelection {
  return { ranges: [], anchor: null }
}

/**
 * Applies a click on a target range, according to the mode.
 *
 * @param selection Current selection.
 * @param target Range aimed at by the click (a cell, a whole row or a whole column).
 * @param position Clicked cell, new starting point.
 * @param mode Simple click, Shift+click, Ctrl+click or Alt+click.
 * @param stretch Extends the range from the starting point to the target.
 */
function applySelection(
  selection: GridSelection,
  target: CellRange,
  position: CellPosition,
  mode: SelectMode,
  stretch: (anchor: CellPosition) => CellRange,
): GridSelection {
  if (mode === 'extend' && selection.anchor) {
    const ranges = selection.ranges.slice(0, -1)
    // The extended range keeps the effect of its click: a drag that unselects
    // or toggles goes on doing so.
    const effect = selection.ranges[selection.ranges.length - 1]?.effect
    const extended = effect ? { ...stretch(selection.anchor), effect } : stretch(selection.anchor)
    return { ranges: [...ranges, extended], anchor: selection.anchor }
  }
  switch (mode) {
    case 'add':
      return { ranges: [...selection.ranges, target], anchor: position }
    case 'remove':
    case 'toggle':
      return { ranges: [...selection.ranges, { ...target, effect: mode }], anchor: position }
    default:
      return { ranges: [target], anchor: position }
  }
}

/**
 * Selects a cell.
 *
 * @param selection Current selection.
 * @param row View row.
 * @param column Column.
 * @param mode How the click changes the selection (`SelectMode`).
 */
export function selectCell(
  selection: GridSelection,
  row: number,
  column: number,
  mode: SelectMode,
): GridSelection {
  return applySelection(
    selection,
    { top: row, bottom: row, left: column, right: column },
    { row, column },
    mode,
    (anchor) => ({
      top: Math.min(anchor.row, row),
      bottom: Math.max(anchor.row, row),
      left: Math.min(anchor.column, column),
      right: Math.max(anchor.column, column),
    }),
  )
}

/**
 * Selects a whole row.
 *
 * @param selection Current selection.
 * @param row View row.
 * @param columnCount Number of columns.
 * @param mode How the click changes the selection (`SelectMode`).
 */
export function selectRow(
  selection: GridSelection,
  row: number,
  columnCount: number,
  mode: SelectMode,
): GridSelection {
  const right = columnCount - 1
  return applySelection(
    selection,
    { top: row, bottom: row, left: 0, right },
    { row, column: 0 },
    mode,
    (anchor) => ({
      top: Math.min(anchor.row, row),
      bottom: Math.max(anchor.row, row),
      left: 0,
      right,
    }),
  )
}

/**
 * Selects a whole column.
 *
 * @param selection Current selection.
 * @param column Column.
 * @param rowCount Number of view rows.
 * @param mode How the click changes the selection (`SelectMode`).
 */
export function selectColumn(
  selection: GridSelection,
  column: number,
  rowCount: number,
  mode: SelectMode,
): GridSelection {
  const bottom = rowCount - 1
  return applySelection(
    selection,
    { top: 0, bottom, left: column, right: column },
    { row: 0, column },
    mode,
    (anchor) => ({
      top: 0,
      bottom,
      left: Math.min(anchor.column, column),
      right: Math.max(anchor.column, column),
    }),
  )
}

/**
 * Selects the whole grid.
 *
 * @param rowCount Number of view rows.
 * @param columnCount Number of columns.
 */
export function selectAll(rowCount: number, columnCount: number): GridSelection {
  if (rowCount === 0 || columnCount === 0) {
    return emptySelection()
  }
  return {
    ranges: [{ top: 0, bottom: rowCount - 1, left: 0, right: columnCount - 1 }],
    anchor: { row: 0, column: 0 },
  }
}

/**
 * Inverts the selection over the whole grid (Alt+click on the corner): each
 * selected cell is unselected, each other one selected. Without a selection,
 * everything is selected; with everything selected, nothing is.
 *
 * @param selection Current selection.
 * @param rowCount Number of view rows.
 * @param columnCount Number of columns.
 */
export function invertAll(
  selection: GridSelection,
  rowCount: number,
  columnCount: number,
): GridSelection {
  if (!hasSelection(selection)) {
    return selectAll(rowCount, columnCount)
  }
  const inverted: GridSelection = {
    ranges: [
      ...selection.ranges,
      { top: 0, bottom: rowCount - 1, left: 0, right: columnCount - 1, effect: 'toggle' },
    ],
    anchor: selection.anchor,
  }
  // Nothing left: an empty selection, without the ranges that cancel out.
  return hasSelection(inverted) ? inverted : emptySelection()
}

/**
 * Tells whether a cell is selected.
 *
 * @param selection Selection.
 * @param row View row.
 * @param column Column.
 */
export function isSelected(selection: GridSelection, row: number, column: number): boolean {
  return stateOf(selection.ranges, row, column)
}

/**
 * Is a whole column selected, over every row of the view? Its header then
 * shows as selected.
 *
 * @param selection Selection.
 * @param column Column.
 * @param rowCount Number of view rows.
 * @returns `false` for an empty view.
 */
export function isColumnSelected(
  selection: GridSelection,
  column: number,
  rowCount: number,
): boolean {
  return spanSelected(selection.ranges, rowCount, 'top', 'bottom', (row) =>
    stateOf(selection.ranges, row, column),
  )
}

/**
 * Is a whole row selected, over every column? Its number then shows as
 * selected.
 *
 * @param selection Selection.
 * @param row View row.
 * @param columnCount Number of columns.
 * @returns `false` without columns.
 */
export function isRowSelected(selection: GridSelection, row: number, columnCount: number): boolean {
  return spanSelected(selection.ranges, columnCount, 'left', 'right', (column) =>
    stateOf(selection.ranges, row, column),
  )
}

/**
 * Is every index of a span selected, from 0 to `count` excluded? Measured on
 * the pieces cut along the bounds of the ranges, each selected or not as a
 * whole, never index by index: a whole column of a large result stays quick.
 *
 * @param ranges Ranges of a selection.
 * @param count Length of the span.
 * @param start Start bound of the ranges along the span (`top` or `left`).
 * @param end End bound of the ranges along the span (`bottom` or `right`).
 * @param at State of the cell at an index of the span.
 */
function spanSelected(
  ranges: CellRange[],
  count: number,
  start: 'top' | 'left',
  end: 'bottom' | 'right',
  at: (index: number) => boolean,
): boolean {
  if (count === 0 || ranges.length === 0) {
    return false
  }
  const starts = cuts(ranges, start, end).filter((index) => index > 0 && index < count)
  return [0, ...starts].every(at)
}

/**
 * State of a cell once the ranges are applied in their order.
 *
 * @param ranges Ranges of a selection.
 * @param row View row.
 * @param column Column.
 */
function stateOf(ranges: CellRange[], row: number, column: number): boolean {
  let selected = false
  for (const range of ranges) {
    if (row >= range.top && row <= range.bottom && column >= range.left && column <= range.right) {
      selected = range.effect === undefined ? true : range.effect === 'toggle' && !selected
    }
  }
  return selected
}

/**
 * Tells whether a selection holds at least one cell: ranges that unselect
 * every cell leave none.
 *
 * @param selection Selection.
 */
export function hasSelection(selection: GridSelection): boolean {
  return selectedBlocks(selection.ranges).length > 0
}

/**
 * Rectangles whose union is the selected cells. Without a range that
 * unselects or toggles, these are the ranges themselves, which may overlap.
 * Otherwise the grid is cut along the bounds of every range: each piece is
 * selected or not as a whole, and the selected ones are kept, disjoint.
 *
 * @param ranges Ranges of a selection.
 */
function selectedBlocks(ranges: CellRange[]): CellRange[] {
  if (ranges.every((range) => range.effect === undefined)) {
    return ranges
  }
  const rows = cuts(ranges, 'top', 'bottom')
  const columns = cuts(ranges, 'left', 'right')
  const blocks: CellRange[] = []
  for (let row = 0; row < rows.length - 1; row++) {
    for (let column = 0; column < columns.length - 1; column++) {
      const top = rows[row]!
      const left = columns[column]!
      if (stateOf(ranges, top, left)) {
        blocks.push({ top, bottom: rows[row + 1]! - 1, left, right: columns[column + 1]! - 1 })
      }
    }
  }
  return blocks
}

/**
 * Indexes where the state of the cells may change along an axis: the first
 * index of each range and the one after its last, sorted.
 *
 * @param ranges Ranges.
 * @param start Start bound (`top` or `left`).
 * @param end End bound (`bottom` or `right`).
 */
function cuts(ranges: CellRange[], start: 'top' | 'left', end: 'bottom' | 'right'): number[] {
  const indexes = new Set<number>()
  for (const range of ranges) {
    indexes.add(range[start])
    indexes.add(range[end] + 1)
  }
  return [...indexes].sort((a, b) => a - b)
}

/**
 * Is every cell of a selection's frame selected? The selected rows are then
 * all selected on the same columns, which an `IN` clause needs. Measured
 * on the pieces cut along the bounds of the ranges, each selected or not as
 * a whole, never cell by cell: a whole column of a large result stays
 * quick.
 *
 * @param selection Selection.
 * @returns `false` without a selection.
 */
export function selectionIsFull(selection: GridSelection): boolean {
  const ranges = selection.ranges
  const rows = cuts(ranges, 'top', 'bottom')
  const columns = cuts(ranges, 'left', 'right')
  const pieces = rows
    .slice(0, -1)
    .map((top) => columns.slice(0, -1).map((left) => stateOf(ranges, top, left)))
  const usedRows = pieces.filter((line) => line.some(Boolean))
  if (usedRows.length === 0) {
    return false
  }
  const usedColumns = columns.slice(0, -1).map((_, column) => pieces.some((line) => line[column]))
  return usedRows.every((line) =>
    line.every((selected, column) => selected || !usedColumns[column]),
  )
}

/**
 * Size of a selection's frame: number of rows and of columns it touches,
 * counted without listing them (a whole column of a large result).
 *
 * @param selection Selection.
 * @returns `null` without a selection.
 */
export function selectionSize(selection: GridSelection): { rows: number; columns: number } | null {
  const blocks = selectedBlocks(selection.ranges)
  if (blocks.length === 0) {
    return null
  }
  return {
    rows: coveredCount(blocks, 'top', 'bottom'),
    columns: coveredCount(blocks, 'left', 'right'),
  }
}

/**
 * Number of indexes covered by at least one range, between the given bounds.
 *
 * @param ranges Ranges.
 * @param start Start bound (`top` or `left`).
 * @param end End bound (`bottom` or `right`).
 */
function coveredCount(ranges: CellRange[], start: 'top' | 'left', end: 'bottom' | 'right'): number {
  const spans = ranges.map((range) => [range[start], range[end]] as const)
  spans.sort((a, b) => a[0] - b[0])
  let count = 0
  // Last index counted: the spans are sorted by their start.
  let reached = Number.NEGATIVE_INFINITY
  for (const [first, last] of spans) {
    const from = Math.max(first, reached + 1)
    if (last >= from) {
      count += last - from + 1
      reached = last
    }
  }
  return count
}

/**
 * Part of the grid to copy or to export: rows and columns, in the displayed
 * order. It holds indexes only, never the rows themselves; a serialiser
 * (tabular copy, CSV...) reads its cells with `frameCell`.
 */
export interface GridFrame {
  /**
   * Source row of each row of the frame, from top to bottom; `undefined` for
   * a view row that no longer exists.
   */
  rows: (number | undefined)[]
  /**
   * Index in the `SELECT` of each column of the frame, from left to right.
   */
  fields: number[]
  /**
   * Tells whether a cell, given by its row and its column in the frame, is
   * selected: an unselected cell, inside the frame of a discontinuous
   * selection, is written empty. Absent when every cell is selected.
   */
  selected?: (row: number, column: number) => boolean
}

/**
 * Frame of a selection: the rows and the columns it touches, an unselected
 * cell inside this frame being left out.
 *
 * @param selection Selection.
 * @param view View: indexes of the source rows.
 * @param order Index in the `SELECT` of each displayed column.
 */
export function selectionFrame(
  selection: GridSelection,
  view: number[],
  order: number[],
): GridFrame {
  const blocks = selectedBlocks(selection.ranges)
  const rowIndexes = coveredIndexes(blocks, 'top', 'bottom')
  const columnIndexes = coveredIndexes(blocks, 'left', 'right')
  return {
    rows: rowIndexes.map((row) => view[row]),
    fields: columnIndexes.map((column) => order[column] ?? column),
    selected: (row, column) =>
      isSelected(selection, rowIndexes[row] ?? -1, columnIndexes[column] ?? -1),
  }
}

/**
 * Frame of the whole view: its rows, sorted and filtered, and all the
 * columns, in the displayed order. The frame copies the view, which grows in
 * place during a reception (`updateView`): a download keeps the rows of the
 * moment it starts.
 *
 * @param view View: indexes of the source rows.
 * @param order Index in the `SELECT` of each displayed column.
 */
export function viewFrame(view: number[], order: number[]): GridFrame {
  return { rows: view.slice(), fields: order }
}

/**
 * Is every cell of a frame selected? A discontinuous selection leaves some
 * out, among the rows and the columns it touches.
 *
 * @param frame Frame.
 */
export function frameIsFull(frame: GridFrame): boolean {
  const selected = frame.selected
  if (selected === undefined) {
    return true
  }
  for (let row = 0; row < frame.rows.length; row++) {
    for (let column = 0; column < frame.fields.length; column++) {
      if (!selected(row, column)) {
        return false
      }
    }
  }
  return true
}

/**
 * Cell of a frame.
 *
 * @param frame Frame.
 * @param rows Rows of the result.
 * @param row Row in the frame.
 * @param column Column in the frame.
 * @returns The value, `null` for NULL, `undefined` for an unselected cell.
 */
export function frameCell(
  frame: GridFrame,
  rows: Cell[][],
  row: number,
  column: number,
): Cell | undefined {
  if (frame.selected && !frame.selected(row, column)) {
    return undefined
  }
  const source = frame.rows[row]
  const field = frame.fields[column]
  return source === undefined || field === undefined ? null : (rows[source]?.[field] ?? null)
}

/**
 * Raw copy of the selection: the values as they are, separated by tabs, one
 * line per row of the result, ready to paste into a spreadsheet.
 *
 * The text covers the rows and the columns touched by the selection
 * (`selectionFrame`); an unselected cell inside this frame is copied empty.
 * NULL is copied as an empty cell. Quotes go through as they are; the
 * control characters of a value or of a column name are written out
 * (`rawCell`).
 *
 * @param selection Selection.
 * @param view View: indexes of the source rows.
 * @param rows Rows of the result.
 * @param columns Names of the columns.
 * @param withHeaders
 *     Adds a first line with the names of the copied columns, except for a
 *     single cell, copied as its value alone.
 * @param order
 *     Index in the `SELECT` of each displayed column, when the columns have
 *     been moved: the selection is on the displayed positions.
 */
export function selectionToText(
  selection: GridSelection,
  view: number[],
  rows: Cell[][],
  columns: string[],
  withHeaders: boolean,
  order: number[] = columns.map((_, index) => index),
): string {
  return frameToText(selectionFrame(selection, view, order), rows, columns, withHeaders)
}

/**
 * Tabular text of a frame (see `selectionToText`).
 *
 * @param frame Frame.
 * @param rows Rows of the result.
 * @param columns Names of the columns.
 * @param withHeaders
 *     Adds a first line with the names of the columns, except for a single
 *     cell.
 */
function frameToText(
  frame: GridFrame,
  rows: Cell[][],
  columns: string[],
  withHeaders: boolean,
): string {
  const lines = frame.rows.map((_, row) =>
    frame.fields.map((_, column) => rawCell(frameCell(frame, rows, row, column) ?? '')).join('\t'),
  )
  const singleCell = frame.rows.length === 1 && frame.fields.length === 1
  if (withHeaders && frame.fields.length > 0 && !singleCell) {
    lines.unshift(frame.fields.map((field) => rawCell(columns[field] ?? '')).join('\t'))
  }
  return lines.join('\n')
}

/**
 * Cells of a selection that lies in a single column, for the data explorer:
 * from top to bottom, each with the number of its row in the grid (from 1).
 *
 * @param selection Selection.
 * @param view View: indexes of the source rows.
 * @param rows Rows of the result.
 * @param order Index in the `SELECT` of each displayed column.
 * @returns
 *     The index in the `SELECT` of the column and its selected cells; `null`
 *     without a selection, `'several'` if it covers several columns.
 */
export function selectedColumnCells(
  selection: GridSelection,
  view: number[],
  rows: Cell[][],
  order: number[],
): { column: number; cells: DataCell[] } | 'several' | null {
  const blocks = selectedBlocks(selection.ranges)
  const positions = coveredIndexes(blocks, 'left', 'right')
  if (positions.length === 0) {
    return null
  }
  if (positions.length > 1) {
    return 'several'
  }
  const column = order[positions[0]!] ?? positions[0]!
  const cells = coveredIndexes(blocks, 'top', 'bottom').map((row) => {
    const source = view[row]
    return { row: row + 1, value: source === undefined ? null : (rows[source]?.[column] ?? null) }
  })
  return { column, cells }
}

/**
 * Rows of a selection, for the data explorer: from top to bottom, each with
 * the number of its row in the grid (from 1) and its selected cells, in the
 * displayed order of the columns.
 *
 * @param selection Selection.
 * @param view View: indexes of the source rows.
 * @param rows Rows of the result.
 * @param order Index in the `SELECT` of each displayed column.
 * @param columns Names of the columns, in the order of the `SELECT`.
 */
export function selectedRecords(
  selection: GridSelection,
  view: number[],
  rows: Cell[][],
  order: number[],
  columns: string[],
): DataRecord[] {
  const blocks = selectedBlocks(selection.ranges)
  const positions = coveredIndexes(blocks, 'left', 'right')
  return coveredIndexes(blocks, 'top', 'bottom').map((row) => {
    const source = view[row]
    const fields = positions
      .filter((position) =>
        blocks.some(
          (block) =>
            block.top <= row &&
            row <= block.bottom &&
            block.left <= position &&
            position <= block.right,
        ),
      )
      .map((position) => {
        const column = order[position] ?? position
        return {
          column: columns[column] ?? '',
          value: source === undefined ? null : (rows[source]?.[column] ?? null),
        }
      })
    return { row: row + 1, fields }
  })
}

/**
 * Indexes covered by at least one range, sorted, between the given bounds.
 *
 * @param ranges Ranges.
 * @param start Start bound (`top` or `left`).
 * @param end End bound (`bottom` or `right`).
 */
function coveredIndexes(
  ranges: CellRange[],
  start: 'top' | 'left',
  end: 'bottom' | 'right',
): number[] {
  const indexes = new Set<number>()
  for (const range of ranges) {
    for (let index = range[start]; index <= range[end]; index++) {
      indexes.add(index)
    }
  }
  return [...indexes].sort((a, b) => a - b)
}

/**
 * Literal spelling of the control characters that have a well-known one
 * (C escape sequences, ASCII table).
 */
const CONTROL_ESCAPES: Record<number, string> = {
  0x00: '\\0',
  0x07: '\\a',
  0x08: '\\b',
  0x09: '\\t',
  0x0a: '\\n',
  0x0b: '\\v',
  0x0c: '\\f',
  0x0d: '\\r',
  0x1b: '\\e',
}

/**
 * Value copied as it is, its control characters written out: a tab becomes
 * `\t`, a line break `\n`, etc. (`CONTROL_ESCAPES`); a control character
 * without a known spelling becomes `\xHH` (hexadecimal code). The copy thus
 * keeps one value per cell and one line per row of the result.
 *
 * The `\` already present stay as they are (decision of ticket #3): a `\t`
 * written in the value is no longer told apart from a tab. This copy is made
 * to be quick; an exact export will go through CSV or TSV.
 *
 * @param value Value to copy.
 */
function rawCell(value: string): string {
  let text = ''
  for (const character of value) {
    const code = character.codePointAt(0) ?? 0
    const control = code < 0x20 || (code >= 0x7f && code <= 0x9f)
    text += control
      ? (CONTROL_ESCAPES[code] ?? `\\x${code.toString(16).toUpperCase().padStart(2, '0')}`)
      : character
  }
  return text
}
