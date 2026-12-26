/**
 * Open documents (tabs at the top of the screen), whatever their kind, and
 * the active one. What a kind has of its own is in its store: the SQL editors
 * in `editors.ts`, the notebooks in `notebooks.ts`.
 *
 * Everything is saved on the server side: the name and the order as soon as
 * they change, the content by the store of its kind. When the page opens, the
 * documents come back, and the active one is remembered with the display
 * settings of the user. There is always at least one open document: an empty
 * editor takes the place of the last one closed.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { closeDocument, listDocuments, reopenDocument, reorderDocuments } from '@/api/documents'
import type { OpenDocument } from '@/api/generated/OpenDocument'
import type { BatchProgress } from '@/api/querySession/selectors'
import { type EditorEntry, useEditorsStore } from '@/stores/editors'
import { useExplorerStore } from '@/stores/explorer'
import { useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'
import { useUserDisplayStore } from '@/stores/userDisplay'

/**
 * Document open in the interface.
 */
export type DocumentEntry = EditorEntry | NotebookEntry

export const useDocumentsStore = defineStore('documents', () => {
  /**
   * Open documents, in the order of the tabs.
   */
  const documents = ref<DocumentEntry[]>([])

  /**
   * Id of the active document, `null` before loading.
   */
  const activeId = ref<number | null>(null)

  /**
   * Progress of the last run of each document, `null` before its first
   * query. Told by its view, shown by its tab.
   */
  const progress = ref<Record<number, BatchProgress | null>>({})

  /**
   * Open document `id`, `null` if it is not open.
   *
   * @param id Id of the document.
   */
  function find(id: number | null): DocumentEntry | null {
    return documents.value.find((entry) => entry.id === id) ?? null
  }

  /**
   * Active document, `null` before loading.
   */
  const active = computed(() => find(activeId.value))

  /**
   * Interface document built from the server's.
   *
   * @param received Document received from the server.
   */
  function entryOf(received: OpenDocument): DocumentEntry {
    return received.kind === 'editor'
      ? useEditorsStore().received(received)
      : useNotebooksStore().received(received)
  }

  /**
   * Makes a document active, and remembers it with the display settings of
   * the user.
   *
   * @param id Id of the document.
   */
  function activate(id: number): void {
    activeId.value = id
    useUserDisplayStore().display.active_document = id
  }

  /**
   * Adds a document after the others and makes it active.
   *
   * @param entry Document.
   */
  function add(entry: DocumentEntry): void {
    documents.value = [...documents.value, entry]
    activate(entry.id)
  }

  /**
   * Loads the open documents; with none, creates an editor.
   */
  async function load(): Promise<void> {
    documents.value = (await listDocuments()).map(entryOf)
    const first = documents.value[0]
    if (first === undefined) {
      await useEditorsStore().create(null)
      return
    }
    activate((find(useUserDisplayStore().display.active_document) ?? first).id)
  }

  /**
   * Saves at once the changes of a document that still wait.
   *
   * @param id Id of the document.
   */
  async function save(id: number): Promise<void> {
    if (find(id)?.kind === 'editor') {
      await useEditorsStore().save(id)
    } else {
      await flushNotebook(id)
    }
  }

  /**
   * Saves at once the changes of a notebook that still wait: its display,
   * the texts and the displays of its cells.
   *
   * @param id Id of the notebook.
   */
  async function flushNotebook(id: number): Promise<void> {
    await Promise.all([useNotebooksStore().flush(id), useNotebookCellsStore().flush(id)])
  }

  /**
   * Renames a document.
   *
   * @param id Id of the document.
   * @param name New name.
   */
  async function rename(id: number, name: string): Promise<void> {
    const entry = find(id)
    if (entry?.kind === 'editor') {
      entry.name = name
      await save(id)
    } else if (entry) {
      await useNotebooksStore().rename(id, name)
    }
  }

  /**
   * Closes a document (can be reopened until its purge), its changes saved
   * first. The server deletes at once a draft that holds nothing. Its
   * neighbour becomes active. The last document closed is replaced by an
   * empty editor.
   *
   * @param id Id of the document.
   */
  async function close(id: number): Promise<void> {
    const isEditor = find(id)?.kind === 'editor'
    if (isEditor) {
      await useEditorsStore().flush(id)
    } else {
      await flushNotebook(id)
    }
    await closeDocument(id)
    delete progress.value[id]
    delete useEditorsStore().transactions[id]
    if (isEditor) {
      useEditorsStore().forget(id)
    } else {
      useExplorerStore().forget(id)
      useNotebookCellsStore().forget(id)
    }
    const index = documents.value.findIndex((entry) => entry.id === id)
    documents.value = documents.value.filter((entry) => entry.id !== id)
    if (documents.value.length === 0) {
      await useEditorsStore().create(null)
    } else if (activeId.value === id) {
      activate((documents.value[index] ?? documents.value[index - 1])!.id)
    }
  }

  /**
   * Puts the documents in the given order.
   *
   * @param ids Ids, from the first to the last.
   */
  async function reorder(ids: number[]): Promise<void> {
    documents.value = ids.map(find).filter((entry) => entry !== null)
    await reorderDocuments(ids)
  }

  /**
   * Shows a document of the library: active if it is open, reopened
   * otherwise, after the others.
   *
   * @param id Id of the document.
   */
  async function show(id: number): Promise<void> {
    if (find(id)) {
      activate(id)
      return
    }
    await reopenDocument(id)
    const reopened = (await listDocuments()).find((received) => received.id === id)
    if (reopened) {
      add(entryOf(reopened))
    }
  }

  /**
   * Takes over the card of an open document saved in the library: its name,
   * which the server cleaned, and its state.
   *
   * @param id Id of the document.
   * @param name Name saved.
   * @param saved Saved in the library, `false` for a draft again.
   */
  function applyCard(id: number, name: string, saved: boolean): void {
    const entry = find(id)
    if (entry) {
      entry.name = name
      entry.saved = saved
    }
  }

  return {
    documents,
    activeId,
    active,
    progress,
    find,
    activate,
    add,
    load,
    save,
    rename,
    close,
    reorder,
    show,
    applyCard,
  }
})
