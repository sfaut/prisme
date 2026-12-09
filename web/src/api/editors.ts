/**
 * SQL editors (tabs at the top of the screen) and their result tabs, saved on
 * the server side (`crates/server/src/editors.rs`).
 */

import { type RequestOptions, request } from './http'
import type { Cell } from './querySession/state'
import type { ClosedEditor } from './generated/ClosedEditor'
import type { Editor } from './generated/Editor'
import type { EditorDisplay } from './generated/EditorDisplay'
import type { EditorUpdate } from './generated/EditorUpdate'
import type { GridDisplay } from './generated/GridDisplay'
import type { ResultTab } from './generated/ResultTab'
import type { ResultTabUpdate } from './generated/ResultTabUpdate'
import type { TabPivot } from './generated/TabPivot'

/**
 * Open editors, in order, with their saved result tabs.
 */
export async function listEditors(): Promise<Editor[]> {
  return request<Editor[]>('GET', '/api/editors')
}

/**
 * Creates an empty editor, after the others.
 *
 * @param connectionId Initial connection, `null` for none.
 */
export async function createEditor(connectionId: number | null): Promise<Editor> {
  return request<Editor>('POST', '/api/editors', { connection_id: connectionId ?? undefined })
}

/**
 * Saves the name, the text and the connection of an editor.
 *
 * @param id Id of the editor.
 * @param editor Name, text and connection.
 * @param options Options of the request, such as `keepalive` for a save made as the page closes.
 */
export async function updateEditor(
  id: number,
  editor: EditorUpdate,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/editors/${id}`, editor, options)
}

/**
 * Saves the display of an editor: its panels, the tree of its navigator.
 *
 * @param id Id of the editor.
 * @param display Whole display of the editor.
 * @param options Options of the request, such as `keepalive` for a save made as the page closes.
 */
export async function saveEditorDisplay(
  id: number,
  display: EditorDisplay,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/editors/${id}/display`, display, options)
}

/**
 * Closes an editor: it can be reopened until its purge, unless its text is
 * blank (the server then deletes it at once, with its results).
 *
 * @param id Id of the editor.
 */
export async function closeEditor(id: number): Promise<void> {
  await request('DELETE', `/api/editors/${id}`)
}

/**
 * Closes the query session of an editor at once: its connection to the
 * target server closes, and its WebSocket with it. The editor keeps its
 * connection.
 *
 * @param id Id of the editor.
 */
export async function closeSession(id: number): Promise<void> {
  await request('DELETE', `/api/editors/${id}/session`)
}

/**
 * Puts the open editors in the given order.
 *
 * @param ids Ids, from the first to the last.
 */
export async function reorderEditors(ids: number[]): Promise<void> {
  await request('PUT', '/api/editors/order', { ids })
}

/**
 * Closed editors not purged yet, from the most recent to the oldest.
 */
export async function listClosedEditors(): Promise<ClosedEditor[]> {
  return request<ClosedEditor[]>('GET', '/api/editors/closed')
}

/**
 * Reopens a closed editor.
 *
 * @param id Id of the editor.
 */
export async function reopenEditor(id: number): Promise<void> {
  await request('POST', `/api/editors/${id}/reopen`)
}

/**
 * Saved result tabs of an editor, without their rows: each one tells the
 * number of chunks of its rows, read by `readResultChunk`.
 *
 * @param editorId Id of the editor.
 */
export async function listResults(editorId: number): Promise<ResultTab[]> {
  return request<ResultTab[]>('GET', `/api/editors/${editorId}/results`)
}

/**
 * Chunk of the saved rows of a result tab, its rows in their order.
 *
 * @param id Id of the tab.
 * @param position Rank of the chunk, from 0.
 */
export async function readResultChunk(id: number, position: number): Promise<Cell[][]> {
  return request<Cell[][]>('GET', `/api/results/${id}/chunks/${position}`)
}

/**
 * Puts the result tabs of an editor in the given order.
 *
 * @param editorId Id of the editor.
 * @param ids Ids of the tabs, from the first to the last.
 */
export async function reorderResults(editorId: number, ids: number[]): Promise<void> {
  await request('PUT', `/api/editors/${editorId}/results/order`, { ids })
}

/**
 * Renames or pins a result tab.
 *
 * @param id Id of the tab.
 * @param tab Name and pinning.
 */
export async function updateResult(id: number, tab: ResultTabUpdate): Promise<void> {
  await request('PUT', `/api/results/${id}`, tab)
}

/**
 * Saves the display of the grid of a result tab.
 *
 * @param id Id of the tab.
 * @param grid Display, with the columns it was made on.
 * @param options Options of the request (`keepalive` as the page closes).
 */
export async function saveResultGrid(
  id: number,
  grid: GridDisplay,
  options: RequestOptions = {},
): Promise<void> {
  await request('PUT', `/api/results/${id}/grid`, grid, options)
}

/**
 * Saves the configuration of the Pivoteur of a result tab.
 *
 * @param id Id of the tab.
 * @param pivot Configuration, with the columns it was made for.
 */
export async function updateResultPivot(id: number, pivot: TabPivot): Promise<void> {
  await request('PUT', `/api/results/${id}/pivot`, pivot)
}

/**
 * Deletes a result tab and its rows.
 *
 * @param id Id of the tab.
 */
export async function deleteResult(id: number): Promise<void> {
  await request('DELETE', `/api/results/${id}`)
}
