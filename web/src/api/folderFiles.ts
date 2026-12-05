/**
 * Files of the allowed folders of a connection, for the object navigator
 * (`crates/server/src/navigator/folder_files.rs`): the root (the allowed
 * folders, and the extensions the engine lacks), the entries of a folder,
 * the columns of a file. Each request names the editor whose navigator reads
 * them, whose console receives their queries.
 */

import { request } from './http'
import type { ColumnInfo } from './generated/ColumnInfo'
import type { FilesRoot } from './generated/FilesRoot'
import type { FolderEntry } from './generated/FolderEntry'

/**
 * Query string of a request: the path asked, then the editor.
 *
 * @param path Absolute path of a folder or a file, absent for the root.
 * @param editorId Editor whose navigator reads it, `null` outside the editors.
 */
function query(path: string | null, editorId: number | null): string {
  const parameters = new URLSearchParams()
  if (path !== null) {
    parameters.set('path', path)
  }
  if (editorId !== null) {
    parameters.set('editor', String(editorId))
  }
  const text = parameters.toString()
  return text === '' ? '' : `?${text}`
}

/**
 * Root of the files of a connection: its allowed folders, `null` with the
 * switch **Dossiers autorisés** off, and the extensions its engine lacks.
 *
 * @param connectionId Id of the connection.
 * @param editorId Editor whose navigator reads it, `null` outside the editors.
 * @throws {ApiError} If the source cannot be reached.
 */
export function filesRoot(connectionId: number, editorId: number | null): Promise<FilesRoot> {
  return request<FilesRoot>('GET', `/api/connections/${connectionId}/files${query(null, editorId)}`)
}

/**
 * Entries of an allowed folder: its subfolders, then the files its engine
 * reads.
 *
 * @param connectionId Id of the connection.
 * @param path Absolute path of the folder.
 * @param editorId Editor whose navigator reads it, `null` outside the editors.
 * @throws {ApiError} If the folder is outside the allowed folders, or unreadable.
 */
export function folderEntries(
  connectionId: number,
  path: string,
  editorId: number | null,
): Promise<FolderEntry[]> {
  return request<FolderEntry[]>(
    'GET',
    `/api/connections/${connectionId}/files/folder${query(path, editorId)}`,
  )
}

/**
 * Columns of a file of an allowed folder, read by its engine.
 *
 * @param connectionId Id of the connection.
 * @param path Absolute path of the file.
 * @param editorId Editor whose navigator reads it, `null` outside the editors.
 * @throws {ApiError} If the engine cannot read the file.
 */
export function fileColumns(
  connectionId: number,
  path: string,
  editorId: number | null,
): Promise<ColumnInfo[]> {
  return request<ColumnInfo[]>(
    'GET',
    `/api/connections/${connectionId}/files/columns${query(path, editorId)}`,
  )
}
