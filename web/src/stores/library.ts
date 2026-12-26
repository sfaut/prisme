/**
 * Library of the documents and its window: the saved documents, their folders
 * and badges, the drafts not purged yet (`crates/server/src/library.rs`).
 *
 * One window browses, saves and changes: the tree of the folders, the list
 * of the place shown, and the card of the document selected, changed in
 * place. Saving a draft opens the same window on its card; the folder shown
 * is where it goes. The library is read again from the server each time the
 * window opens and after each change: it is small, and the server alone
 * knows the purges and the badges it creates.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import type { DocumentCard } from '@/api/generated/DocumentCard'
import type { Library } from '@/api/generated/Library'
import type { LibraryDocument } from '@/api/generated/LibraryDocument'
import {
  createFolder,
  deleteFolder,
  loadLibrary,
  saveDocumentCard,
  unsaveDocument,
  updateFolder,
} from '@/api/library'
import { useDocumentsStore } from '@/stores/documents'

import type { LibraryPlace } from '@/components/library/libraryView'
import { notify } from '@/components/ui/toasts'

/**
 * Runs an action of the library window; its failure, the server's message
 * for the user, shows as an error message.
 *
 * @param action Action to run.
 */
export async function attempt(action: () => Promise<void>): Promise<void> {
  try {
    await action()
  } catch (error) {
    notify(error instanceof Error ? error.message : String(error), 'error')
  }
}

/**
 * Card of a document as it stands in the library: what saving it sends back.
 *
 * @param document Document of the library.
 * @param library Library, for the names of its badges.
 */
export function cardOf(entry: LibraryDocument, library: Library): DocumentCard {
  return {
    name: entry.name,
    description: entry.description,
    folder_id: entry.folder_id,
    badges: entry.badges.map((id) => library.badges.find((badge) => badge.id === id)?.name ?? ''),
  }
}

/**
 * Name of a new folder, before the user types its own.
 */
const NEW_FOLDER = 'Nouveau dossier'

export const useLibraryStore = defineStore('library', () => {
  /**
   * Library as last read, `null` before the first reading.
   */
  const library = ref<Library | null>(null)

  /**
   * Is the window open?
   */
  const open = ref(false)

  /**
   * Place shown in the window.
   */
  const place = ref<LibraryPlace>({ kind: 'folder', id: null })

  /**
   * Document whose card is shown, `null` for none: the card is then hidden.
   */
  const selectedId = ref<number | null>(null)

  /**
   * Draft being saved, `null` outside a save: its card stays shown whatever
   * the place, and goes to the folder shown.
   */
  const savingId = ref<number | null>(null)

  /**
   * Folder whose name is being typed in the path bar, `null` for none: the
   * one renamed, or the one just created.
   */
  const renamingId = ref<number | null>(null)

  /**
   * Document whose card is shown, `null` for none.
   */
  const selected = computed(
    () => library.value?.documents.find((entry) => entry.id === selectedId.value) ?? null,
  )

  /**
   * Reads the library again.
   */
  async function load(): Promise<void> {
    library.value = await loadLibrary()
    if (selectedId.value !== null && selected.value === null) {
      selectedId.value = null
    }
  }

  /**
   * Opens the window to browse the library, on the place last shown.
   */
  async function show(): Promise<void> {
    savingId.value = null
    selectedId.value = null
    await load()
    open.value = true
  }

  /**
   * Saving of a document, from its tab: a draft opens the window on its card,
   * to be placed in the folder shown; a saved document opens it on its card,
   * in its folder.
   *
   * @param id Id of the document.
   */
  async function save(id: number): Promise<void> {
    await load()
    const entry = library.value?.documents.find((item) => item.id === id)
    if (entry === undefined) {
      return
    }
    if (entry.saved) {
      savingId.value = null
      place.value = { kind: 'folder', id: entry.folder_id }
    } else {
      savingId.value = id
      if (place.value.kind !== 'folder') {
        place.value = { kind: 'folder', id: null }
      }
    }
    selectedId.value = id
    open.value = true
  }

  /**
   * Shows a place, and closes the card unless a draft is being saved.
   *
   * @param shown Place to show.
   */
  function goTo(shown: LibraryPlace): void {
    place.value = shown
    selectedId.value = savingId.value
    renamingId.value = null
  }

  /**
   * Selects a document, its card shown; `null` hides the card, except that of
   * a draft being saved.
   *
   * @param id Id of the document, `null` for none.
   */
  function select(id: number | null): void {
    selectedId.value = id ?? savingId.value
  }

  /**
   * Saves the card of a document; a draft becomes saved. The open document
   * takes its name.
   *
   * @param id Id of the document.
   * @param card Its whole card.
   */
  async function saveCard(id: number, card: DocumentCard): Promise<void> {
    const documents = useDocumentsStore()
    // A text save waiting would send the name it holds, after this one.
    await documents.save(id)
    await saveDocumentCard(id, card)
    if (savingId.value === id) {
      savingId.value = null
    }
    await load()
    const saved = library.value?.documents.find((entry) => entry.id === id)
    if (saved !== undefined) {
      documents.applyCard(id, saved.name, saved.saved)
    }
  }

  /**
   * Moves a saved document to a folder.
   *
   * @param id Id of the document.
   * @param folderId Folder, `null` for the root.
   */
  async function moveDocument(id: number, folderId: number | null): Promise<void> {
    const entry = library.value?.documents.find((item) => item.id === id)
    if (library.value !== null && entry !== undefined && entry.folder_id !== folderId) {
      await saveCard(id, { ...cardOf(entry, library.value), folder_id: folderId })
    }
  }

  /**
   * Takes a document out of the library: a draft again, purged after the
   * retention of the closed documents once closed.
   *
   * @param id Id of the document.
   */
  async function unsave(id: number): Promise<void> {
    await unsaveDocument(id)
    selectedId.value = null
    await load()
    const entry = library.value?.documents.find((item) => item.id === id)
    if (entry !== undefined) {
      useDocumentsStore().applyCard(id, entry.name, false)
    }
  }

  /**
   * Creates a folder in the folder shown (at the root from a view), shows it
   * and starts typing its name. It is named "Nouveau dossier", numbered
   * when the name is taken.
   */
  async function addFolder(): Promise<void> {
    const parentId = place.value.kind === 'folder' ? place.value.id : null
    const taken = new Set(
      (library.value?.folders ?? [])
        .filter((folder) => folder.parent_id === parentId)
        .map((folder) => folder.name.toLowerCase()),
    )
    let name = NEW_FOLDER
    for (let rank = 2; taken.has(name.toLowerCase()); rank++) {
      name = `${NEW_FOLDER} ${rank}`
    }
    const folder = await createFolder({ name, parent_id: parentId })
    await load()
    goTo({ kind: 'folder', id: folder.id })
    renamingId.value = folder.id
  }

  /**
   * Renames or moves a folder.
   *
   * @param id Id of the folder.
   * @param name Its name.
   * @param parentId Folder that holds it, `null` for the root.
   */
  async function changeFolder(id: number, name: string, parentId: number | null): Promise<void> {
    await updateFolder(id, { name, parent_id: parentId })
    await load()
  }

  /**
   * Deletes an empty folder, and shows its parent.
   *
   * @param id Id of the folder.
   */
  async function removeFolder(id: number): Promise<void> {
    const parentId = library.value?.folders.find((folder) => folder.id === id)?.parent_id ?? null
    await deleteFolder(id)
    await load()
    goTo({ kind: 'folder', id: parentId })
  }

  return {
    library,
    open,
    place,
    selectedId,
    savingId,
    renamingId,
    selected,
    load,
    show,
    save,
    goTo,
    select,
    saveCard,
    moveDocument,
    unsave,
    addFolder,
    changeFolder,
    removeFolder,
  }
})
