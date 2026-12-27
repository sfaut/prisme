/**
 * Cell whose result a chart cell draws: its text is the name of that cell
 * (`docs/roadmaps/ABSCISSE.md`, step 14), as the SQL of another cell would
 * read it.
 */

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { cellDisplay, showsResult } from '@/stores/notebookCells'

import { isSameName } from './cellName'

/**
 * Cell that a chart draws, `null` without one: none is chosen, or it is no
 * longer there.
 *
 * @param chart Chart cell.
 * @param cells Cells of the notebook.
 */
export function drawnCell(chart: NotebookCell, cells: NotebookCell[]): NotebookCell | null {
  return cells.find((cell) => cell.kind === 'sql' && isSameName(cell.name, chart.text)) ?? null
}

/**
 * Cell whose runs a cell shows: itself, or the one that a chart draws.
 *
 * @param cell Cell.
 * @param cells Cells of the notebook.
 */
export function ranCell(cell: NotebookCell, cells: NotebookCell[]): NotebookCell | null {
  return cell.kind === 'chart' ? drawnCell(cell, cells) : cell
}

/**
 * Does the page need the rows of a SQL cell: it shows its result, or an
 * unfolded chart draws it?
 *
 * @param cell SQL cell.
 * @param cells Cells of the notebook.
 */
export function needsRows(cell: NotebookCell, cells: NotebookCell[]): boolean {
  return (
    showsResult(cell) ||
    cells.some(
      (chart) =>
        chart.kind === 'chart' && !cellDisplay(chart).folded && isSameName(chart.text, cell.name),
    )
  )
}
