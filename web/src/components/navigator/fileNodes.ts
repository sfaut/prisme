/**
 * Nodes of the files of the allowed folders, in the object navigator
 * (`docs/roadmaps/DUCKDB.md`, decisions 49 to 51): a folder **Fichiers** after
 * the databases of a source whose engine reads files (DuckDB, SQLite), one
 * row per allowed folder, its subfolders, then the files its engine reads,
 * each with its size; a file opens on its columns, as a table.
 *
 * ```text
 * source
 * ├─ base…
 * └─ Fichiers           (signe interdit : switch « Dossiers autorisés » coupé)
 *    └─ D:\data          ── sous-dossier ── …
 *       ├─ ventes.parquet  12,4 Mo ── colonnes
 *       └─ shop.duckdb     3,1 Mo   (base : « Attacher une base… »)
 * ```
 *
 * The keys of these nodes hold the connection then the path
 * (`dir:1/D:\data`, `file:1/D:\data\ventes.parquet`), which `filesKeyTarget`
 * reads back when a line opens, to read its folder or its file. The
 * functions of this module do not depend on the display.
 */

import type { ColumnInfo } from '@/api/generated/ColumnInfo'
import type { FileFormat } from '@/api/generated/FileFormat'
import type { FolderEntry } from '@/api/generated/FolderEntry'
import { i18n } from '@/i18n'
import { formatBytes } from '@/utils/format'
import type { ConnectionFiles } from '@/stores/folderFiles'

import { type NavigatorNode, type Place, columnDetails, loadingNode } from './navigatorNodes'

/**
 * Tooltip of the folder **Fichiers** of a connection that lists no folder.
 */
const t = i18n.global.t

/**
 * Marker of the folder **Fichiers** of a connection that lists no folder.
 */
const forbidden = () => ({
  kind: 'forbidden' as const,
  title: t('navigator.forbidden.title'),
  description: t('navigator.forbidden.description'),
})

/**
 * Folder or file whose line opens, read back from its key.
 */
export interface FilesKeyTarget {
  /**
   * What the line shows: a folder, read by its entries, or a file, read by
   * its columns.
   */
  kind: 'dir' | 'file'
  /**
   * Id of the connection.
   */
  connectionId: number
  /**
   * Absolute path of the folder or the file.
   */
  path: string
}

/**
 * Folder or file of a node's key, `null` for another node.
 *
 * @param key Key of a node of the tree.
 */
export function filesKeyTarget(key: string): FilesKeyTarget | null {
  const match = /^(dir|file):(\d+)\/(.+)$/s.exec(key)
  if (match === null) {
    return null
  }
  return { kind: match[1] as 'dir' | 'file', connectionId: Number(match[2]), path: match[3]! }
}

/**
 * Folder **Fichiers** of a source: `chargement…` until its root is read; a
 * leaf with a forbidden sign when the connection lists no folder; one row
 * per allowed folder otherwise.
 *
 * @param connectionId Id of the connection.
 * @param files Files of the connection read so far, `undefined` if never read.
 */
export function filesFolder(
  connectionId: number,
  files: ConnectionFiles | undefined,
): NavigatorNode {
  const place: Place = { connectionId, namespace: [] }
  const key = `folder:files:${connectionId}/`
  const node = { key, label: t('navigator.folder.files'), entry: 'folder' as const, ...place }
  const root = files?.root ?? null
  if (root === null) {
    return { ...node, isLeaf: false, children: [loadingNode(key, place)] }
  }
  if (root.folders === null) {
    return { ...node, isLeaf: true, marker: forbidden() }
  }
  const missing = new Map(root.missing_extensions.map((item) => [item.format, item.extension]))
  return {
    ...node,
    label: `${t('navigator.folder.files')} (${root.folders.length})`,
    isLeaf: root.folders.length === 0,
    children: root.folders.map((path) => dirNode(place, path, path, files!, missing)),
  }
}

/**
 * Node of a folder: `chargement…` until its entries are read, then its
 * subfolders and its files; an empty folder is a leaf.
 *
 * @param place Connection of the source.
 * @param label Name shown: the whole path of an allowed folder, the name of
 *     a subfolder.
 * @param path Absolute path of the folder.
 * @param files Files of the connection read so far.
 * @param missing Extensions the engine lacks, by format.
 */
function dirNode(
  place: Place,
  label: string,
  path: string,
  files: ConnectionFiles,
  missing: ReadonlyMap<FileFormat, string>,
): NavigatorNode {
  const key = `dir:${place.connectionId}/${path}`
  const entries = files.folders[path]
  return {
    key,
    label,
    entry: 'folder',
    ...place,
    isLeaf: entries?.length === 0,
    children:
      entries === undefined
        ? [loadingNode(key, place)]
        : entries.map((entry) => entryNode(place, entry, files, missing)),
  }
}

/**
 * Node of an entry of a folder: a subfolder, or a file.
 *
 * @param place Connection of the source.
 * @param entry Entry read.
 * @param files Files of the connection read so far.
 * @param missing Extensions the engine lacks, by format.
 */
function entryNode(
  place: Place,
  entry: FolderEntry,
  files: ConnectionFiles,
  missing: ReadonlyMap<FileFormat, string>,
): NavigatorNode {
  if (entry.kind === 'folder') {
    return dirNode(place, entry.name, entry.path, files, missing)
  }
  const key = `file:${place.connectionId}/${entry.path}`
  const missingExtension = missing.get(entry.format) ?? null
  const columns = files.columns[entry.path]
  const node: NavigatorNode = {
    key,
    label: entry.name,
    entry: 'file',
    ...place,
    note: formatBytes(entry.size),
    file: { path: entry.path, format: entry.format, missingExtension, reading: entry.reading },
    isLeaf: entry.format === 'database',
  }
  if (missingExtension !== null) {
    node.marker = {
      kind: 'missing',
      title: t('navigator.missing.title', { extension: missingExtension }),
      description: t('navigator.missing.description'),
    }
  }
  if (entry.format !== 'database') {
    node.children =
      columns === undefined ? [loadingNode(key, place)] : columnNodes(key, place, columns)
  }
  return node
}

/**
 * Columns of a file, shown as those of a table, aligned on the longest name.
 *
 * @param base Key of the file's node.
 * @param place Connection of the source.
 * @param columns Columns read by the engine.
 */
function columnNodes(base: string, place: Place, columns: ColumnInfo[]): NavigatorNode[] {
  const nameWidth = Math.max(0, ...columns.map((column) => column.name.length))
  return columns.map((column) => ({
    key: `file-column:${base}.${column.name}`,
    label: `${column.name} ${columnDetails(column)}`,
    isLeaf: true,
    entry: 'column' as const,
    ...place,
    column: {
      name: column.name,
      details: columnDetails(column),
      nameWidth,
      primaryKey: false,
      indexed: false,
      foreignKey: false,
    },
  }))
}
