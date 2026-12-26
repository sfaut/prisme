/**
 * Notebooks among the open documents (`documents.ts`). None has a cell yet: a
 * notebook is its name, saved on the server side as soon as it changes.
 */

import { defineStore } from 'pinia'
import { computed } from 'vue'

import { errorMessage } from '@/api/errorMessage'
import type { Notebook } from '@/api/generated/Notebook'
import { after } from '@/api/messages'
import { createNotebook, renameNotebook } from '@/api/notebooks'
import { notify } from '@/components/ui/toasts'
import { i18n } from '@/i18n'
import { useDocumentsStore } from '@/stores/documents'

/**
 * Notebook open in the interface.
 */
export interface NotebookEntry {
  /**
   * Kind of the document.
   */
  kind: 'notebook'
  /**
   * Id of the notebook.
   */
  id: number
  /**
   * Name of the notebook, never empty.
   */
  name: string
  /**
   * Saved in the library: kept when closed. `false` for a draft, purged
   * after its closing.
   */
  saved: boolean
}

export const useNotebooksStore = defineStore('notebooks', () => {
  const documents = useDocumentsStore()

  /**
   * Open notebooks, in the order of the tabs.
   */
  const notebooks = computed(() => documents.documents.filter((entry) => entry.kind === 'notebook'))

  /**
   * Interface notebook built from the server's.
   *
   * @param notebook Notebook received from the server.
   */
  function received(notebook: Notebook): NotebookEntry {
    return { kind: 'notebook', id: notebook.id, name: notebook.name, saved: notebook.saved }
  }

  /**
   * Creates an empty notebook after the other documents, under the default
   * name, and makes it active. A failure shows as an error toast.
   */
  async function create(): Promise<void> {
    try {
      documents.add(received(await createNotebook(i18n.global.t('notebook.new_notebook'))))
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Renames a notebook. A refused name shows as an error toast, and the
   * notebook keeps the one it had.
   *
   * @param id Id of the notebook.
   * @param name New name.
   */
  async function rename(id: number, name: string): Promise<void> {
    const notebook = notebooks.value.find((entry) => entry.id === id)
    if (!notebook) {
      return
    }
    const former = notebook.name
    notebook.name = name
    try {
      await renameNotebook(id, name)
    } catch (failure) {
      if (notebook.name === name) {
        notebook.name = former
      }
      notify(
        after(i18n.global.t('notebook.rename_failed', { name: former }), errorMessage(failure)),
        'error',
      )
    }
  }

  return { notebooks, received, create, rename }
})
