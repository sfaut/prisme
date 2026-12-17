import type { UserFilter } from '@/api/querySession/state'
import { describe, expect, it } from 'vitest'

import type { Cell } from '@/api/querySession/state'

import {
  dropPosition,
  moveColumn,
  estimatedWidth,
  fittedWidth,
  resizedWidth,
  compareCells,
  emptySelection,
  frameCell,
  frameIsFull,
  hasSelection,
  invertAll,
  isColumnSelected,
  isFixedLengthText,
  isRowSelected,
  isSelected,
  nextSort,
  selectAll,
  selectCell,
  selectColumn,
  selectRow,
  selectionFrame,
  selectionIsFull,
  selectionSize,
  selectionToText,
  splitLines,
  selectedColumnCells,
  selectedRecords,
  createViewMemory,
  drawnRange,
  sameColumns,
  type SortState,
  rowTest,
  updateView,
  viewFrame,
  visibleRows,
} from '../resultGrid'

const columns = ['id', 'name', 'city']
const rows: Cell[][] = [
  ['10', 'Zoé', 'Lyon'],
  ['2', 'adam', null],
  ['1', 'Éric', 'Paris'],
]
const noFilter = { text: '', column: null }

describe('fixed-length text', () => {
  it('recognizes CHAR, with or without a length, and only it', () => {
    expect(isFixedLengthText({ family: 'text', name: 'CHAR(4)' })).toBe(true)
    expect(isFixedLengthText({ family: 'text', name: 'CHAR' })).toBe(true)
    expect(isFixedLengthText({ family: 'text', name: 'VARCHAR(20)' })).toBe(false)
    expect(isFixedLengthText({ family: 'text', name: 'TEXT' })).toBe(false)
    expect(isFixedLengthText({ family: 'binary', name: 'BINARY(16)' })).toBe(false)
    expect(isFixedLengthText(undefined)).toBe(false)
  })
})

describe('sort', () => {
  it('compares numbers by value and puts NULL first', () => {
    expect(compareCells('2', '10')).toBeLessThan(0)
    expect(compareCells(null, 'a')).toBeLessThan(0)
    expect(compareCells('a2', 'a10')).toBeLessThan(0)
  })

  it('sorts the view without touching the rows', () => {
    expect(visibleRows(rows, noFilter, { column: 0, direction: 'asc' })).toEqual([2, 1, 0])
    expect(visibleRows(rows, noFilter, { column: 2, direction: 'asc' })).toEqual([1, 0, 2])
    expect(visibleRows(rows, noFilter, { column: 0, direction: 'desc' })).toEqual([0, 1, 2])
    expect(rows[0]?.[0]).toBe('10')
  })

  it('goes from ascending to descending then to no sort', () => {
    const asc = nextSort(null, 1)
    expect(asc).toEqual({ column: 1, direction: 'asc' })
    const desc = nextSort(asc, 1)
    expect(desc).toEqual({ column: 1, direction: 'desc' })
    expect(nextSort(desc, 1)).toBeNull()
    expect(nextSort(desc, 2)).toEqual({ column: 2, direction: 'asc' })
  })
})

describe('user filter', () => {
  it('keeps one by one the rows the view keeps', () => {
    for (const filter of [
      { text: 'PAR', column: null },
      { text: '1', column: 0 },
      { text: 'null', column: 2 },
    ]) {
      const test = rowTest(filter)
      const kept = rows.flatMap((row, index) => (test?.(row) ? [index] : []))
      expect(kept).toEqual(visibleRows(rows, filter, null))
    }
    expect(rowTest({ text: '  ', column: 1 })).toBeNull()
  })

  it('searches in all the columns, case-insensitive', () => {
    expect(visibleRows(rows, { text: 'PAR', column: null }, null)).toEqual([2])
  })

  it('searches in a single column', () => {
    expect(visibleRows(rows, { text: '1', column: 0 }, null)).toEqual([0, 2])
    expect(visibleRows(rows, { text: '1', column: 1 }, null)).toEqual([])
  })

  it('finds NULL by its displayed text', () => {
    expect(visibleRows(rows, { text: 'null', column: 2 }, null)).toEqual([1])
  })
})

describe('selection', () => {
  it('extends a range from the starting point (Shift+click)', () => {
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 1, 'extend')
    expect(selection.ranges).toEqual([{ top: 0, bottom: 1, left: 0, right: 1 }])
    expect(isSelected(selection, 1, 0)).toBe(true)
    expect(isSelected(selection, 2, 0)).toBe(false)
  })

  it('adds ranges (Ctrl+click)', () => {
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 2, 2, 'add')
    expect(isSelected(selection, 0, 0)).toBe(true)
    expect(isSelected(selection, 2, 2)).toBe(true)
    expect(isSelected(selection, 1, 1)).toBe(false)
  })

  it('unselects cells (Ctrl+click on a selected cell), a drag going on unselecting', () => {
    let selection = selectAll(3, 3)
    selection = selectCell(selection, 1, 1, 'remove')
    expect(isSelected(selection, 1, 1)).toBe(false)
    expect(isSelected(selection, 0, 0)).toBe(true)
    selection = selectCell(selection, 2, 2, 'extend')
    expect(selection.ranges[selection.ranges.length - 1]).toEqual({
      top: 1,
      bottom: 2,
      left: 1,
      right: 2,
      effect: 'remove',
    })
    expect(isSelected(selection, 2, 2)).toBe(false)
    expect(isSelected(selection, 2, 0)).toBe(true)
  })

  it('toggles cells from their state before the drag (Alt+click)', () => {
    // Column 0 selected; the drag covers columns 0 and 1 of rows 0 and 1.
    let selection = selectColumn(emptySelection(), 0, 3, 'replace')
    selection = selectCell(selection, 0, 0, 'toggle')
    expect(isSelected(selection, 0, 0)).toBe(false)
    selection = selectCell(selection, 1, 1, 'extend')
    expect(isSelected(selection, 0, 0)).toBe(false)
    expect(isSelected(selection, 1, 0)).toBe(false)
    expect(isSelected(selection, 0, 1)).toBe(true)
    expect(isSelected(selection, 1, 1)).toBe(true)
    // Outside the drag, nothing changes.
    expect(isSelected(selection, 2, 0)).toBe(true)
    expect(isSelected(selection, 2, 1)).toBe(false)
  })

  it('adds again over an unselected cell', () => {
    let selection = selectAll(2, 2)
    selection = selectCell(selection, 0, 0, 'remove')
    selection = selectCell(selection, 0, 0, 'add')
    expect(isSelected(selection, 0, 0)).toBe(true)
  })

  it('has no selection once every cell is unselected', () => {
    expect(hasSelection(emptySelection())).toBe(false)
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    expect(hasSelection(selection)).toBe(true)
    selection = selectCell(selection, 0, 0, 'remove')
    expect(hasSelection(selection)).toBe(false)
    expect(selectionSize(selection)).toBeNull()
    expect(selectedColumnCells(selection, [0, 1, 2], rows, [0, 1, 2])).toBeNull()
  })

  it('selects whole rows and columns', () => {
    let selection = selectRow(emptySelection(), 0, 3, 'replace')
    selection = selectRow(selection, 1, 3, 'extend')
    expect(selection.ranges).toEqual([{ top: 0, bottom: 1, left: 0, right: 2 }])

    selection = selectColumn(emptySelection(), 1, 3, 'replace')
    expect(selection.ranges).toEqual([{ top: 0, bottom: 2, left: 1, right: 1 }])
  })

  it('selects everything, or nothing for an empty grid', () => {
    expect(selectAll(3, 3).ranges).toEqual([{ top: 0, bottom: 2, left: 0, right: 2 }])
    expect(selectAll(0, 3)).toEqual(emptySelection())
  })

  it('tells whether the selected rows all share the same columns', () => {
    expect(selectionIsFull(emptySelection())).toBe(false)
    expect(selectionIsFull(selectAll(3, 3))).toBe(true)
    // Columns 0 and 2, apart: each row on both.
    let selection = selectColumn(emptySelection(), 0, 3, 'replace')
    selection = selectColumn(selection, 2, 3, 'add')
    expect(selectionIsFull(selection)).toBe(true)
    // A diagonal: rows on different columns.
    selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 1, 'add')
    expect(selectionIsFull(selection)).toBe(false)
    // A whole grid with a hole in it.
    expect(selectionIsFull(selectCell(selectAll(3, 3), 1, 1, 'remove'))).toBe(false)
    // Overlapping ranges, covering rows 0 to 2 of column 1.
    selection = selectCell(emptySelection(), 0, 1, 'replace')
    selection = selectCell(selection, 1, 1, 'extend')
    selection = selectColumn(selection, 1, 3, 'add')
    expect(selectionIsFull(selection)).toBe(true)
    // Everything unselected again.
    expect(
      selectionIsFull(selectCell(selectCell(emptySelection(), 0, 0, 'replace'), 0, 0, 'remove')),
    ).toBe(false)
  })

  it('inverts the selection over the whole grid', () => {
    // Nothing selected: everything.
    expect(invertAll(emptySelection(), 3, 3)).toEqual(selectAll(3, 3))
    // Everything selected: nothing.
    expect(invertAll(selectAll(3, 3), 3, 3)).toEqual(emptySelection())
    // Otherwise each cell takes the opposite state.
    const inverted = invertAll(selectColumn(emptySelection(), 1, 3, 'replace'), 3, 3)
    expect(isSelected(inverted, 0, 1)).toBe(false)
    expect(isSelected(inverted, 2, 0)).toBe(true)
    expect(isSelected(inverted, 1, 2)).toBe(true)
    expect(selectionSize(inverted)).toEqual({ rows: 3, columns: 2 })
    // Twice: the selection of the start.
    const back = invertAll(inverted, 3, 3)
    expect([0, 1, 2].map((column) => isSelected(back, 0, column))).toEqual([false, true, false])
    // An empty grid stays without a selection.
    expect(invertAll(emptySelection(), 0, 3)).toEqual(emptySelection())
  })

  it('tells whether a whole column is selected', () => {
    const columnsOf = (selection: ReturnType<typeof emptySelection>, count = 3) =>
      [0, 1, 2].map((column) => isColumnSelected(selection, column, count))
    expect(columnsOf(emptySelection())).toEqual([false, false, false])
    // A cell of the first row only: its column is not.
    expect(columnsOf(selectCell(emptySelection(), 0, 1, 'replace'))).toEqual([false, false, false])
    expect(columnsOf(selectColumn(emptySelection(), 1, 3, 'replace'))).toEqual([false, true, false])
    expect(columnsOf(selectAll(3, 3))).toEqual([true, true, true])
    // A drag over every row of a column, cell by cell.
    let selection = selectCell(emptySelection(), 0, 2, 'replace')
    selection = selectCell(selection, 2, 2, 'extend')
    expect(columnsOf(selection)).toEqual([false, false, true])
    // Two ranges that meet: rows 0 and 1, then row 2.
    selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 0, 'extend')
    selection = selectCell(selection, 2, 0, 'add')
    expect(columnsOf(selection)).toEqual([true, false, false])
    // A hole in a selected column.
    selection = selectCell(selectColumn(emptySelection(), 1, 3, 'replace'), 1, 1, 'remove')
    expect(columnsOf(selection)).toEqual([false, false, false])
    // Rows received after the column was selected are not part of it.
    expect(columnsOf(selectColumn(emptySelection(), 1, 3, 'replace'), 4)).toEqual([
      false,
      false,
      false,
    ])
    // An empty view has no selected column.
    expect(columnsOf(selectAll(3, 3), 0)).toEqual([false, false, false])
  })

  it('tells whether a whole row is selected', () => {
    const rowsOf = (selection: ReturnType<typeof emptySelection>) =>
      [0, 1, 2].map((row) => isRowSelected(selection, row, 3))
    expect(rowsOf(emptySelection())).toEqual([false, false, false])
    expect(rowsOf(selectCell(emptySelection(), 1, 0, 'replace'))).toEqual([false, false, false])
    expect(rowsOf(selectRow(emptySelection(), 1, 3, 'replace'))).toEqual([false, true, false])
    expect(rowsOf(selectAll(3, 3))).toEqual([true, true, true])
    // A drag over every column of a row.
    let selection = selectCell(emptySelection(), 2, 0, 'replace')
    selection = selectCell(selection, 2, 2, 'extend')
    expect(rowsOf(selection)).toEqual([false, false, true])
    // Toggled: the other rows.
    selection = invertAll(selectRow(emptySelection(), 0, 3, 'replace'), 3, 3)
    expect(rowsOf(selection)).toEqual([false, true, true])
    // No columns, no selected row.
    expect(isRowSelected(selectAll(3, 3), 0, 0)).toBe(false)
  })
})

describe('copy', () => {
  const view = [0, 1, 2]

  it('copies a range as tab-separated text, NULL as an empty cell', () => {
    const selection = selectCell(selectCell(emptySelection(), 0, 1, 'replace'), 1, 2, 'extend')
    expect(selectionToText(selection, view, rows, columns, false)).toBe('Zoé\tLyon\nadam\t')
  })

  it('adds the headers on request', () => {
    const selection = selectColumn(emptySelection(), 0, 3, 'replace')
    expect(selectionToText(selection, view, rows, columns, true)).toBe('id\n10\n2\n1')
  })

  it('copies a single cell without its header, its value alone', () => {
    const selection = selectCell(emptySelection(), 0, 1, 'replace')
    expect(selectionToText(selection, view, rows, columns, true)).toBe('Zoé')
    // Two cells of one column keep the header.
    const two = selectCell(selection, 1, 1, 'extend')
    expect(selectionToText(two, view, rows, columns, true)).toBe('name\nZoé\nadam')
  })

  it('follows the sorted view', () => {
    const sorted = visibleRows(rows, noFilter, { column: 0, direction: 'asc' })
    const selection = selectRow(emptySelection(), 0, 3, 'replace')
    expect(selectionToText(selection, sorted, rows, columns, false)).toBe('1\tÉric\tParis')
  })

  it('leaves empty the unselected cells of the frame', () => {
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 2, 'add')
    expect(selectionToText(selection, view, rows, columns, false)).toBe('10\t\n\t')
  })

  it('copies the raw values, quotes included', () => {
    const quoted: Cell[][] = [['v1.1', '"v1.2"', 'dit "oui"']]
    expect(selectionToText(selectAll(1, 3), [0], quoted, columns, false)).toBe(
      'v1.1\t"v1.2"\tdit "oui"',
    )
  })

  it('writes out the control characters', () => {
    const special: Cell[][] = [['a\tb', 'x\r\ny', '\0\x07\b\v\f\x1b']]
    expect(selectionToText(selectAll(1, 3), [0], special, columns, false)).toBe(
      'a\\tb\tx\\r\\ny\t\\0\\a\\b\\v\\f\\e',
    )
  })

  it('writes in hexadecimal a control character without a known spelling', () => {
    const special: Cell[][] = [['\x01\x1f\x7f\x85', 'é', 'ok']]
    expect(selectionToText(selectAll(1, 3), [0], special, columns, false)).toBe(
      '\\x01\\x1F\\x7F\\x85\té\tok',
    )
  })

  it('leaves the backslashes as they are', () => {
    const paths: Cell[][] = [['C:\\dir', 'a\\tb', '']]
    expect(selectionToText(selectAll(1, 3), [0], paths, columns, false)).toBe('C:\\dir\ta\\tb\t')
  })

  it('also writes out the control characters of column names', () => {
    const selection = selectColumn(emptySelection(), 0, 2, 'replace')
    expect(selectionToText(selection, [0, 1], [['1'], ['2']], ['a\tb'], true)).toBe('a\\tb\n1\n2')
  })
})

describe('frames', () => {
  it('covers the rows and columns of a selection, in the displayed order', () => {
    let selection = selectCell(emptySelection(), 2, 0, 'replace')
    selection = selectCell(selection, 0, 1, 'add')
    // Columns moved: the displayed order is city, id, name.
    const frame = selectionFrame(selection, [2, 0, 1], [2, 0, 1])
    expect(frame.rows).toEqual([2, 1])
    expect(frame.fields).toEqual([2, 0])
    // Frame row 0 is view row 0, frame row 1 is view row 2.
    expect(frameCell(frame, rows, 0, 0)).toBeUndefined()
    expect(frameCell(frame, rows, 1, 1)).toBeUndefined()
    expect(frameCell(frame, rows, 0, 1)).toBe('1')
    expect(frameCell(frame, rows, 1, 0)).toBeNull()
  })

  it('counts the rows and columns of a selection, overlaps once', () => {
    expect(selectionSize(emptySelection())).toBeNull()
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 3, 2, 'extend')
    selection = selectCell(selection, 2, 1, 'add')
    selection = selectCell(selection, 9, 1, 'add')
    // Rows 0 to 3, plus 9; columns 0 to 2.
    expect(selectionSize(selection)).toEqual({ rows: 5, columns: 3 })
  })

  it('leaves out of the frame a row or a column whose cells are all unselected', () => {
    let selection = selectAll(3, 3)
    selection = selectRow(selection, 1, 3, 'remove')
    selection = selectColumn(selection, 2, 3, 'toggle')
    // Rows 0 and 2, columns 0 and 1, plus row 1 of column 2, toggled back on.
    expect(selectionSize(selection)).toEqual({ rows: 3, columns: 3 })
    expect(selectionToText(selection, [0, 1, 2], rows, columns, false)).toBe(
      '10\tZoé\t\n\t\t\n1\tÉric\t',
    )
    selection = selectCell(selection, 1, 2, 'remove')
    expect(selectionSize(selection)).toEqual({ rows: 2, columns: 2 })
    expect(selectionToText(selection, [0, 1, 2], rows, columns, false)).toBe('10\tZoé\n1\tÉric')
    const frame = selectionFrame(selection, [0, 1, 2], [0, 1, 2])
    expect(frame.rows).toEqual([0, 2])
    expect(frameIsFull(frame)).toBe(true)
  })

  it('gives NULL apart from an unselected cell', () => {
    const frame = selectionFrame(selectRow(emptySelection(), 1, 3, 'replace'), [0, 1, 2], [0, 1, 2])
    expect(frameCell(frame, rows, 0, 2)).toBeNull()
  })

  it('covers the whole view, every cell selected', () => {
    const sorted = visibleRows(rows, noFilter, { column: 0, direction: 'asc' })
    const frame = viewFrame(sorted, [1, 0, 2])
    expect(frame.rows).toEqual([2, 1, 0])
    // The view grows in place; the frame keeps its rows.
    sorted.push(3)
    expect(frame.rows).toEqual([2, 1, 0])
    expect(frame.selected).toBeUndefined()
    expect(frameCell(frame, rows, 0, 0)).toBe('Éric')
    expect(frameCell(frame, rows, 2, 1)).toBe('10')
  })

  it('tells a frame whose every cell is selected from a discontinuous one', () => {
    expect(frameIsFull(viewFrame([0, 1, 2], [0, 1, 2]))).toBe(true)
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 1, 'extend')
    expect(frameIsFull(selectionFrame(selection, [0, 1, 2], [0, 1, 2]))).toBe(true)
    // Two cells on a diagonal: the two others of their square are left out.
    selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 1, 1, 'add')
    expect(frameIsFull(selectionFrame(selection, [0, 1, 2], [0, 1, 2]))).toBe(false)
  })
})

describe('rows of a selection', () => {
  it('lists each row with its selected cells, in the displayed order', () => {
    // Rows 1 and 3 on two columns, then the third cell of row 2 alone;
    // columns moved: the displayed ones are city, id, name.
    let selection = selectCell(emptySelection(), 0, 0, 'replace')
    selection = selectCell(selection, 2, 1, 'extend')
    selection = selectCell(selection, 1, 0, 'remove')
    selection = selectCell(selection, 1, 1, 'remove')
    selection = selectCell(selection, 1, 2, 'add')
    expect(selectedRecords(selection, [0, 1, 2], rows, [2, 0, 1], columns)).toEqual([
      {
        row: 1,
        fields: [
          { column: 'city', value: 'Lyon' },
          { column: 'id', value: '10' },
        ],
      },
      { row: 2, fields: [{ column: 'name', value: 'adam' }] },
      {
        row: 3,
        fields: [
          { column: 'city', value: 'Paris' },
          { column: 'id', value: '1' },
        ],
      },
    ])
  })

  it('follows the sorted view, NULL included', () => {
    const sorted = visibleRows(rows, noFilter, { column: 0, direction: 'asc' })
    const selection = selectColumn(emptySelection(), 2, 3, 'replace')
    expect(selectedRecords(selection, sorted, rows, [0, 1, 2], columns)).toEqual([
      { row: 1, fields: [{ column: 'city', value: 'Paris' }] },
      { row: 2, fields: [{ column: 'city', value: null }] },
      { row: 3, fields: [{ column: 'city', value: 'Lyon' }] },
    ])
  })

  it('is empty without a selection', () => {
    expect(selectedRecords(emptySelection(), [0, 1, 2], rows, [0, 1, 2], columns)).toEqual([])
  })
})

describe('cells of a single column', () => {
  it('lists the selected cells from top to bottom, in the displayed column', () => {
    let selection = selectCell(emptySelection(), 2, 0, 'replace')
    selection = selectCell(selection, 0, 0, 'add')
    // Columns moved: the first displayed one is "city".
    expect(selectedColumnCells(selection, [0, 1, 2], rows, [2, 0, 1])).toEqual({
      column: 2,
      cells: [
        { row: 1, value: 'Lyon' },
        { row: 3, value: 'Paris' },
      ],
    })
  })

  it('follows the sorted view, NULL included', () => {
    const sorted = visibleRows(rows, noFilter, { column: 0, direction: 'asc' })
    const selection = selectColumn(emptySelection(), 2, 3, 'replace')
    expect(selectedColumnCells(selection, sorted, rows, [0, 1, 2])).toEqual({
      column: 2,
      cells: [
        { row: 1, value: 'Paris' },
        { row: 2, value: null },
        { row: 3, value: 'Lyon' },
      ],
    })
  })

  it('tells an empty selection from one over several columns', () => {
    expect(selectedColumnCells(emptySelection(), [0], rows, [0, 1, 2])).toBeNull()
    expect(
      selectedColumnCells(selectRow(emptySelection(), 0, 3, 'replace'), [0], rows, [0, 1, 2]),
    ).toBe('several')
  })
})

describe('column width', () => {
  it('follows the pointer in rem, without going below the minimum', () => {
    expect(resizedWidth(120, 35.6, 16)).toBe('max(var(--grid-column-min-width), 9.75rem)')
    expect(resizedWidth(120, -30, 16)).toBe('max(var(--grid-column-min-width), 5.625rem)')
    expect(resizedWidth(120, -500, 16)).toBe('max(var(--grid-column-min-width), 0rem)')
    // A larger root text: the same pixels make fewer rem.
    expect(resizedWidth(120, 40, 20)).toBe('max(var(--grid-column-min-width), 8rem)')
  })
})

describe('estimated or fitted width', () => {
  const rows: Cell[][] = [['a'], ['x'.repeat(80)], ...Array.from({ length: 300 }, () => ['b'])]

  /**
   * Width the browser computes for a text of `chars` characters, capped by
   * `max`.
   *
   * @param chars Number of characters.
   * @param max Variable of the cap.
   */
  const width = (chars: number, max: string) =>
    `clamp(var(--grid-column-min-width), calc(${chars} * var(--grid-char-width) + var(--grid-cell-room)), var(${max}))`

  it('estimates on the first rows, with a cap', () => {
    // The name and the room of the sort button: 2 + 2 characters.
    expect(estimatedWidth('id', [['1']], 0)).toBe(width(4, '--grid-estimated-max-width'))
    expect(estimatedWidth('texte', rows, 0)).toBe(width(80, '--grid-estimated-max-width'))
    // Long value beyond the first 200 rows: ignored by the estimate.
    expect(estimatedWidth('texte', [...rows.slice(2), ['x'.repeat(80)]], 0)).toBe(
      width(7, '--grid-estimated-max-width'),
    )
  })

  it('fits on all the rows, with a higher cap', () => {
    expect(fittedWidth('texte', [...rows.slice(2), ['x'.repeat(80)]], 0)).toBe(
      width(80, '--grid-fitted-max-width'),
    )
  })
})

describe('column move', () => {
  it('inserts the column at the drop position', () => {
    // a b c d: b dropped at the far right, then at the far left.
    expect(moveColumn([0, 1, 2, 3], 1, 4)).toEqual({ order: [0, 2, 3, 1], position: 3 })
    expect(moveColumn([0, 1, 2, 3], 1, 0)).toEqual({ order: [1, 0, 2, 3], position: 0 })
    // Dropped just before or just after itself: nothing moves.
    expect(moveColumn([0, 1, 2, 3], 1, 1).order).toEqual([0, 1, 2, 3])
    expect(moveColumn([0, 1, 2, 3], 1, 2).order).toEqual([0, 1, 2, 3])
  })

  it('chooses the position after the middle of the headers', () => {
    const centers = [50, 150, 250]
    expect(dropPosition(centers, 10)).toBe(0)
    expect(dropPosition(centers, 160)).toBe(2)
    expect(dropPosition(centers, 400)).toBe(3)
  })

  it('copies the columns in the displayed order', () => {
    const selection = selectRow(emptySelection(), 0, 3, 'replace')
    expect(selectionToText(selection, [0], rows, columns, true, [2, 0, 1])).toBe(
      'city\tid\tname\nLyon\t10\tZoé',
    )
  })
})

describe('updateView', () => {
  // Rows with duplicates in each column, so that the stability of the sort is tested.
  const data: Cell[][] = Array.from({ length: 1200 }, (_, index) => [
    String((index * 37) % 50),
    `item ${(index * 13) % 40}`,
  ])
  const noFilter: UserFilter = { text: '', column: null }

  /**
   * Feeds the rows to the memory by batches, in one array that grows as the store does,
   * and pairs each view given by the memory with the full computation.
   *
   * @param batch Size of each batch.
   * @param userFilter User filter of the view.
   * @param sort Sort of the view, `null` for none.
   * @returns The pairs (view of the memory, full computation), one per batch.
   */
  function receiveBy(
    batch: number,
    userFilter: UserFilter = noFilter,
    sort: SortState | null = null,
  ): [number[], number[]][] {
    const received: Cell[][] = []
    const memory = createViewMemory()
    const pairs: [number[], number[]][] = []
    for (let start = 0; start < data.length; start += batch) {
      received.push(...data.slice(start, start + batch))
      pairs.push([
        // A copy: the view grows in place.
        updateView(memory, received, userFilter, sort).slice(),
        visibleRows(received, userFilter, sort),
      ])
    }
    return pairs
  }

  it('gives the same view as a full computation, batch after batch', () => {
    const sorts: (SortState | null)[] = [
      null,
      { column: 0, direction: 'asc' },
      { column: 1, direction: 'desc' },
    ]
    for (const sort of sorts) {
      for (const [actual, expected] of receiveBy(100, noFilter, sort)) {
        expect(actual).toEqual(expected)
      }
    }
  })

  it('applies a filter to the rows received since', () => {
    const userFilter: UserFilter = { text: 'item 1', column: 1 }
    for (const [actual, expected] of receiveBy(100, userFilter, { column: 0, direction: 'asc' })) {
      expect(actual).toEqual(expected)
    }
  })

  it('starts again on a new array, a new user filter or a new sort', () => {
    const memory = createViewMemory()
    updateView(memory, data, noFilter, null)
    const fresh = data.slice(0, 10)
    expect(updateView(memory, fresh, noFilter, null)).toEqual(visibleRows(fresh, noFilter, null))
    const userFilter: UserFilter = { text: '3', column: 0 }
    expect(updateView(memory, fresh, userFilter, null)).toEqual(
      visibleRows(fresh, userFilter, null),
    )
  })

  it('grows the view in place, and starts a new one for a new array', () => {
    const received = data.slice(0, 5)
    const memory = createViewMemory()
    const first = updateView(memory, received, noFilter, null)
    received.push(...data.slice(5, 6))
    expect(updateView(memory, received, noFilter, null)).toBe(first)
    expect(first).toEqual([0, 1, 2, 3, 4, 5])
    const fresh = updateView(memory, data.slice(0, 2), noFilter, null)
    expect(fresh).not.toBe(first)
    expect(fresh).toEqual([0, 1])
  })
})

describe('sameColumns', () => {
  it('compares the names and their order', () => {
    expect(sameColumns(['id', 'name'], ['id', 'name'])).toBe(true)
    expect(sameColumns(['id', 'name'], ['name', 'id'])).toBe(false)
    expect(sameColumns(['id'], ['id', 'name'])).toBe(false)
  })
})

describe('updateView by chunks', () => {
  it('ends on the same view as a single computation', () => {
    const rows: Cell[][] = Array.from({ length: 1000 }, (_, index) => [String((index * 31) % 97)])
    const userFilter = { text: '', column: null }
    const sort = { column: 0, direction: 'desc' as const }
    const memory = createViewMemory()
    let view: number[] = []
    let calls = 0
    do {
      view = updateView(memory, rows, userFilter, sort, 150)
      calls++
    } while (memory.scanned < rows.length)
    expect(calls).toBe(7)
    expect(view).toEqual(visibleRows(rows, userFilter, sort))
  })
})

describe('drawnRange', () => {
  /**
   * Rows to draw for rows of 24 pixels, a visible area of 10 rows and 20 rows
   * beyond each edge.
   *
   * @param scrollTop Scroll position, in pixels.
   * @param count Number of rows of the view.
   */
  const range = (scrollTop: number, count: number) => drawnRange(scrollTop, 240, 24, count, 20)

  it('draws the visible rows and their margins, at the top and further down', () => {
    expect(range(0, 1000)).toEqual({ start: 0, end: 30 })
    expect(range(2400, 1000)).toEqual({ start: 80, end: 130 })
  })

  it('stops at the last row, and draws nothing without rows', () => {
    expect(range(23_760, 1000)).toEqual({ start: 970, end: 1000 })
    expect(range(0, 0)).toEqual({ start: 0, end: 0 })
  })

  it('draws nothing beyond a view that shrank, until the scroll position follows', () => {
    // Scrolled down to row 500, then a filter keeps 10 rows.
    expect(range(12_000, 10)).toEqual({ start: 10, end: 10 })
  })

  it('costs the same whatever the number of rows', () => {
    // A billion rows: two divisions, without going through the rows (a
    // computation per row would not end within the time of the test).
    expect(range(24_000_000_000, 1_000_000_000)).toEqual({
      start: 999_999_980,
      end: 1_000_000_000,
    })
  })
})

describe('splitLines', () => {
  it('cuts a value at its line breaks, whatever their form', () => {
    expect(splitLines('a\nb')).toEqual(['a', 'b'])
    expect(splitLines('a\r\nb')).toEqual(['a', 'b'])
    expect(splitLines('a\rb')).toEqual(['a', 'b'])
    expect(splitLines('a\r\n\nb')).toEqual(['a', '', 'b'])
    expect(splitLines('\n')).toEqual(['', ''])
  })

  it('gives a single line to a value without line break', () => {
    expect(splitLines('abc')).toEqual(['abc'])
    expect(splitLines('')).toEqual([''])
  })
})
