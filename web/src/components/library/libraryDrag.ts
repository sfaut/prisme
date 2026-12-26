/**
 * Dragging in the library: a saved document or a folder, from the list or the
 * tree, dropped on a folder or on the root ("Mes documents"). The item
 * dragged is kept here, as the browser lets read its data only on the
 * drop: a folder shows during the drag whether it takes it. A folder never
 * goes into itself nor into one of its subfolders, and an item is never
 * dropped where it already is.
 */
import { type Ref, ref } from 'vue'

import type { Library } from '@/api/generated/Library'
import { attempt, useLibraryStore } from '@/stores/library'

import { isInside } from './libraryView'

/**
 * Item dragged in the library.
 */
export type DraggedItem = { kind: 'document'; id: number } | { kind: 'folder'; id: number }

/**
 * Item being dragged, `null` outside a drag.
 */
export const dragged = ref<DraggedItem | null>(null)

/**
 * Can the item dragged go into a folder?
 *
 * @param library Library.
 * @param item Item dragged.
 * @param folderId Folder targeted, `null` for the root.
 */
export function canDrop(
  library: Library,
  item: DraggedItem | null,
  folderId: number | null,
): boolean {
  if (item === null) {
    return false
  }
  if (item.kind === 'document') {
    const entry = library.documents.find((candidate) => candidate.id === item.id)
    return entry !== undefined && entry.saved && entry.folder_id !== folderId
  }
  const folder = library.folders.find((candidate) => candidate.id === item.id)
  return (
    folder !== undefined &&
    folder.parent_id !== folderId &&
    !isInside(library.folders, folderId, item.id)
  )
}

/**
 * Starts the drag of an item.
 *
 * @param event Start of the drag.
 * @param item Item dragged.
 */
export function startDrag(event: DragEvent, item: DraggedItem): void {
  dragged.value = item
  if (event.dataTransfer !== null) {
    event.dataTransfer.effectAllowed = 'move'
    // Firefox starts a drag only with data.
    event.dataTransfer.setData('text/plain', `${item.kind}:${item.id}`)
  }
}

/**
 * Ends the drag, dropped or not.
 */
export function endDrag(): void {
  dragged.value = null
}

/**
 * Folder, or root, on which the items of the library are dropped.
 */
export interface FolderDrop {
  /**
   * Is a droppable item over it? It then shows it.
   */
  over: Ref<boolean>
  /**
   * Item over it: taken if it can go there.
   */
  onDragover: (event: DragEvent) => void
  /**
   * Item leaving it.
   */
  onDragleave: () => void
  /**
   * Item dropped: moved there.
   */
  onDrop: (event: DragEvent) => void
}

/**
 * Makes a folder, or the root, take the items dropped on it.
 *
 * @param folderId Folder, `null` for the root.
 */
export function useFolderDrop(folderId: () => number | null): FolderDrop {
  const store = useLibraryStore()
  const over = ref(false)

  function onDragover(event: DragEvent): void {
    if (store.library !== null && canDrop(store.library, dragged.value, folderId())) {
      event.preventDefault()
      over.value = true
    }
  }

  function onDrop(event: DragEvent): void {
    event.preventDefault()
    over.value = false
    const item = dragged.value
    dragged.value = null
    const library = store.library
    if (library === null || !canDrop(library, item, folderId()) || item === null) {
      return
    }
    if (item.kind === 'document') {
      void attempt(() => store.moveDocument(item.id, folderId()))
      return
    }
    const folder = library.folders.find((candidate) => candidate.id === item.id)
    if (folder !== undefined) {
      void attempt(() => store.changeFolder(folder.id, folder.name, folderId()))
    }
  }

  return { over, onDragover, onDragleave: () => (over.value = false), onDrop }
}
