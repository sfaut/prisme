/**
 * Files of the allowed folders of the connections, read for the object
 * navigator and kept in memory, common to all the navigators as the
 * catalogs (`catalog` store): the root of each connection, then the entries
 * of each folder and the columns of each file, read when their line opens.
 * Reading the root again forgets the folders and the files read: the
 * navigator reads again those still open.
 */

import { defineStore } from 'pinia'
import { ref } from 'vue'

import { fileColumns, filesRoot, folderEntries } from '@/api/folderFiles'
import type { ColumnInfo } from '@/api/generated/ColumnInfo'
import type { FilesRoot } from '@/api/generated/FilesRoot'
import type { FolderEntry } from '@/api/generated/FolderEntry'

/**
 * Files of a connection, read so far.
 */
export interface ConnectionFiles {
  /**
   * Root: the allowed folders and the extensions the engine lacks; `null`
   * while it is being read.
   */
  root: FilesRoot | null
  /**
   * Entries of the folders read, by path.
   */
  folders: Record<string, FolderEntry[]>
  /**
   * Columns of the files read, by path.
   */
  columns: Record<string, ColumnInfo[]>
}

export const useFolderFilesStore = defineStore('folderFiles', () => {
  /**
   * Files of each connection read, by id.
   */
  const files = ref<Record<number, ConnectionFiles>>({})

  /**
   * Reads the root of the files of a connection, unless it is in memory.
   * A new reading forgets the folders and the files read.
   *
   * @param connectionId Id of the connection.
   * @param refresh Reads it again even if it is in memory.
   * @param editorId Editor whose navigator reads it, `null` outside the editors.
   * @throws {ApiError} If the source cannot be reached.
   */
  async function loadRoot(
    connectionId: number,
    refresh: boolean,
    editorId: number | null,
  ): Promise<void> {
    if (!refresh && files.value[connectionId] !== undefined) {
      return
    }
    const previous = files.value[connectionId]
    files.value[connectionId] ??= { root: null, folders: {}, columns: {} }
    try {
      const root = await filesRoot(connectionId, editorId)
      files.value[connectionId] = { root, folders: {}, columns: {} }
    } catch (failure) {
      // Nothing readable: the next opening of the source tries again.
      if (previous === undefined) {
        delete files.value[connectionId]
      }
      throw failure
    }
  }

  /**
   * Reads the entries of a folder of a connection whose root was read.
   *
   * @param connectionId Id of the connection.
   * @param path Absolute path of the folder.
   * @param editorId Editor whose navigator reads it, `null` outside the editors.
   * @throws {ApiError} If the folder cannot be read.
   */
  async function loadFolder(
    connectionId: number,
    path: string,
    editorId: number | null,
  ): Promise<void> {
    const entries = await folderEntries(connectionId, path, editorId)
    const read = files.value[connectionId]
    if (read !== undefined) {
      read.folders[path] = entries
    }
  }

  /**
   * Reads the columns of a file of a connection whose root was read.
   *
   * @param connectionId Id of the connection.
   * @param path Absolute path of the file.
   * @param editorId Editor whose navigator reads it, `null` outside the editors.
   * @throws {ApiError} If its engine cannot read the file.
   */
  async function loadColumns(
    connectionId: number,
    path: string,
    editorId: number | null,
  ): Promise<void> {
    const columns = await fileColumns(connectionId, path, editorId)
    const read = files.value[connectionId]
    if (read !== undefined) {
      read.columns[path] = columns
    }
  }

  /**
   * Files of a connection read so far, `undefined` if its root was never
   * read.
   *
   * @param connectionId Id of the connection.
   */
  function filesOf(connectionId: number): ConnectionFiles | undefined {
    return files.value[connectionId]
  }

  return { files, loadRoot, loadFolder, loadColumns, filesOf }
})
