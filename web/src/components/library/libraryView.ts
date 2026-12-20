/**
 * What the library window shows, computed from the library as the server
 * sends it (`GET /api/library`): the place shown (a view, a folder or a
 * badge), the path of a folder, the folders and editors of a place, the
 * counts of the tree, and the search over the name, the description, the
 * badges and the connection of the editors. Pure functions, without state:
 * the window (`LibraryDialog.vue`) and the store (`stores/library.ts`) hold
 * it.
 */
import { i18n } from '@/i18n'
import type { Library } from '@/api/generated/Library'
import type { LibraryEditor } from '@/api/generated/LibraryEditor'
import type { LibraryFolder } from '@/api/generated/LibraryFolder'

/**
 * Place shown by the library: every saved editor, the drafts, a folder
 * (`null` for the root, "Mes éditeurs"), or the editors of a badge.
 */
export type LibraryPlace =
  | { kind: 'all' }
  | { kind: 'drafts' }
  | { kind: 'folder'; id: number | null }
  | { kind: 'badge'; id: number }

/**
 * Name of the root of the folders, in the language shown.
 */
export function rootName(): string {
  return i18n.global.t('library.root')
}

/**
 * Folders from the root to `id`, the folder included; empty for the root.
 *
 * @param folders Folders of the library.
 * @param id Folder, `null` for the root.
 */
export function folderPath(folders: LibraryFolder[], id: number | null): LibraryFolder[] {
  const path: LibraryFolder[] = []
  let current = folders.find((folder) => folder.id === id)
  // A folder appears once in a path: a tree without cycle, checked by the server.
  while (current !== undefined && !path.includes(current)) {
    path.unshift(current)
    const parent = current.parent_id
    current = folders.find((folder) => folder.id === parent)
  }
  return path
}

/**
 * Text of the place of a folder: "Mes éditeurs", or its path from the root
 * without it ("Ventes › Analyses").
 *
 * @param folders Folders of the library.
 * @param id Folder, `null` for the root.
 */
export function folderLabel(folders: LibraryFolder[], id: number | null): string {
  const path = folderPath(folders, id)
  return path.length === 0 ? rootName() : path.map((folder) => folder.name).join(' › ')
}

/**
 * Folders directly under a folder, in the order of their names.
 *
 * @param folders Folders of the library, in the order of their names.
 * @param parentId Folder, `null` for the root.
 */
export function childFolders(folders: LibraryFolder[], parentId: number | null): LibraryFolder[] {
  return folders.filter((folder) => folder.parent_id === parentId)
}

/**
 * Is `id` the folder `ancestorId` or one of its subfolders? A folder never
 * moves there.
 *
 * @param folders Folders of the library.
 * @param id Folder checked, `null` for the root.
 * @param ancestorId Folder that would hold it.
 */
export function isInside(folders: LibraryFolder[], id: number | null, ancestorId: number): boolean {
  return folderPath(folders, id).some((folder) => folder.id === ancestorId)
}

/**
 * Number of saved editors of a folder, its subfolders included.
 *
 * @param library Library.
 * @param id Folder, `null` for the root: every saved editor.
 */
export function folderCount(library: Library, id: number | null): number {
  return library.editors.filter(
    (editor) => editor.saved && (id === null || isInside(library.folders, editor.folder_id, id)),
  ).length
}

/**
 * Lowercase text without accents, to compare a search with a text.
 *
 * @param text Text.
 */
export function folded(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

/**
 * Does an editor match a search? Each word of the search is in its name,
 * its description, one of its badges or the name of its connection, case
 * and accents ignored.
 *
 * @param editor Editor.
 * @param words Words of the search, folded (`folded`).
 * @param badgeNames Names of the badges, by id.
 * @param connectionName Name of its connection, empty for none.
 */
export function matches(
  editor: LibraryEditor,
  words: string[],
  badgeNames: Map<number, string>,
  connectionName: string,
): boolean {
  const text = folded(
    [
      editor.name,
      editor.description,
      ...editor.badges.map((id) => badgeNames.get(id) ?? ''),
      connectionName,
    ].join('\n'),
  )
  return words.every((word) => text.includes(word))
}

/**
 * Words of a search, folded; none for a blank search.
 *
 * @param query Search typed.
 */
export function searchWords(query: string): string[] {
  return folded(query)
    .split(/\s+/u)
    .filter((word) => word !== '')
}

/**
 * Compares two editors by name, for the editors of a folder.
 *
 * @param a First editor.
 * @param b Second editor.
 */
function byName(a: LibraryEditor, b: LibraryEditor): number {
  return a.name.localeCompare(b.name, i18n.global.locale.value, { sensitivity: 'base' })
}

/**
 * Editors shown for a place and a search. With a search, every editor that
 * matches it, saved ones then drafts, wherever they are; without, those of
 * the place: by name in a folder, the most recently changed first
 * otherwise (the server's order), the open drafts first among the drafts.
 *
 * @param library Library.
 * @param place Place shown.
 * @param query Search typed.
 * @param connectionName Name of a connection, empty for none.
 */
export function shownEditors(
  library: Library,
  place: LibraryPlace,
  query: string,
  connectionName: (id: number | null) => string,
): LibraryEditor[] {
  const words = searchWords(query)
  if (words.length > 0) {
    const badgeNames = new Map(library.badges.map((badge) => [badge.id, badge.name]))
    return library.editors
      .filter((editor) => matches(editor, words, badgeNames, connectionName(editor.connection_id)))
      .sort((a, b) => Number(b.saved) - Number(a.saved))
  }
  switch (place.kind) {
    case 'all':
      return library.editors.filter((editor) => editor.saved)
    case 'drafts':
      return library.editors
        .filter((editor) => !editor.saved)
        .sort((a, b) => Number(b.open) - Number(a.open))
    case 'badge':
      return library.editors.filter((editor) => editor.saved && editor.badges.includes(place.id))
    case 'folder':
      return library.editors
        .filter((editor) => editor.saved && editor.folder_id === place.id)
        .sort(byName)
  }
}
