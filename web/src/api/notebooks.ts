/**
 * Notebooks, saved on the server side (`crates/server/src/notebooks.rs`).
 * They are listed, ordered, closed and reopened as documents (`documents.ts`).
 */

import { type RequestOptions, request } from './http'
import type { CellRun } from './generated/CellRun'
import type { CellLinks } from './generated/CellLinks'
import type { CellDisplay } from './generated/CellDisplay'
import type { CellSource } from './generated/CellSource'
import type { NewCell } from './generated/NewCell'
import type { Notebook } from './generated/Notebook'
import type { NotebookCell } from './generated/NotebookCell'
import type { NotebookDisplay } from './generated/NotebookDisplay'
import type { Cell } from './querySession/state'
import { parseRows } from './rowsText'

/**
 * Creates an empty notebook, after the other documents.
 *
 * @param name Its name.
 */
export async function createNotebook(name: string): Promise<Notebook> {
  return request<Notebook>('POST', '/api/notebooks', { name })
}

/**
 * Renames a notebook.
 *
 * @param id Id of the notebook.
 * @param name New name, without forbidden character.
 */
export async function renameNotebook(id: number, name: string): Promise<void> {
  await request('PUT', `/api/notebooks/${id}`, { name })
}

/**
 * Saves the display of a notebook: its width, its panels, its place.
 *
 * @param id Id of the notebook.
 * @param display Whole display of the notebook.
 * @param options Options of the request, such as `keepalive` for a save made as the page closes.
 */
export async function saveNotebookDisplay(
  id: number,
  display: NotebookDisplay,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/notebooks/${id}/display`, display, options)
}

/**
 * Cells of a notebook, from the first to the last.
 *
 * @param id Id of the notebook.
 */
export async function listCells(id: number): Promise<NotebookCell[]> {
  return request<NotebookCell[]>('GET', `/api/notebooks/${id}/cells`)
}

/**
 * Inserts an empty cell.
 *
 * @param id Id of the notebook.
 * @param cell Cell to insert: its kind, its rank, its source.
 * @returns The cell, under its default name.
 */
export async function insertCell(id: number, cell: NewCell): Promise<NotebookCell> {
  return request<NotebookCell>('POST', `/api/notebooks/${id}/cells`, cell)
}

/**
 * Puts the cells of a notebook in the given order.
 *
 * @param id Id of the notebook.
 * @param ids Ids of the cells, from the first to the last.
 */
export async function reorderCells(id: number, ids: number[]): Promise<void> {
  await request('PUT', `/api/notebooks/${id}/cells/order`, { ids })
}

/**
 * Deletes a cell.
 *
 * @param id Id of the notebook.
 * @param cellId Id of the cell.
 */
export async function deleteCell(id: number, cellId: number): Promise<void> {
  await request('DELETE', `/api/notebooks/${id}/cells/${cellId}`)
}

/**
 * Renames a cell.
 *
 * @param id Id of the notebook.
 * @param cellId Id of the cell.
 * @param name New name.
 * @returns The name, as the server cleaned it.
 */
export async function renameCell(id: number, cellId: number, name: string): Promise<string> {
  const body = { name }
  const renamed = await request<{ name: string }>(
    'PUT',
    `/api/notebooks/${id}/cells/${cellId}/name`,
    body,
  )
  return renamed.name
}

/**
 * Saves the text of a cell.
 *
 * @param id Id of the notebook.
 * @param cellId Id of the cell.
 * @param text Whole text.
 * @param options Options of the request, such as `keepalive` for a save made as the page closes.
 */
export async function saveCellText(
  id: number,
  cellId: number,
  text: string,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/notebooks/${id}/cells/${cellId}/text`, { text }, options)
}

/**
 * Changes where a SQL cell runs.
 *
 * @param id Id of the notebook.
 * @param cellId Id of the cell.
 * @param source New source.
 */
export async function changeCellSource(
  id: number,
  cellId: number,
  source: CellSource,
): Promise<void> {
  await request('PUT', `/api/notebooks/${id}/cells/${cellId}/source`, source)
}

/**
 * Saves the display of a cell: what it shows, its heights, its grid.
 *
 * @param id Id of the notebook.
 * @param cellId Id of the cell.
 * @param display Whole display of the cell.
 * @param options Options of the request, such as `keepalive` for a save made as the page closes.
 */
export async function saveCellDisplay(
  id: number,
  cellId: number,
  display: CellDisplay,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/notebooks/${id}/cells/${cellId}/display`, display, options)
}

/**
 * Runs kept of the cells of a notebook, the oldest first: of each cell, the
 * last success and the last attempt after it.
 *
 * @param id Id of the notebook.
 */
export async function listRuns(id: number): Promise<CellRun[]> {
  return request<CellRun[]>('GET', `/api/notebooks/${id}/runs`)
}

/**
 * What each SQL cell of a notebook reads, from the texts saved, and whether
 * it writes out of the notebook.
 *
 * @param id Id of the notebook.
 */
export async function listLinks(id: number): Promise<CellLinks[]> {
  return request<CellLinks[]>('GET', `/api/notebooks/${id}/links`)
}

/**
 * Rows of a page of `readRunRows`, all but the last one.
 */
export const RUN_PAGE_ROWS = 10_000

/**
 * Reads a page of the rows of a run.
 *
 * @param id Id of the notebook.
 * @param runId Id of the run.
 * @param page Rank of the page, from 0.
 */
export async function readRunRows(id: number, runId: number, page: number): Promise<Cell[][]> {
  return request<Cell[][]>('GET', `/api/notebooks/${id}/runs/${runId}/rows/${page}`, undefined, {
    read: parseRows,
  })
}
