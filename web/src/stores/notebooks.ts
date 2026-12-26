/**
 * Notebooks open in the interface: what a notebook has of its own, beside
 * what every document has (`documents.ts`): its creation, its name, which is
 * that of its file, and its display (`docs/roadmaps/NOTEBOOK.md`, decision
 * 3). Its cells are in `notebookCells.ts`.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { notebooksFlavor } from '@/api/engines'
import { errorMessage } from '@/api/errorMessage'
import type { Flavor } from '@/api/generated/Flavor'
import type { Notebook } from '@/api/generated/Notebook'
import type { NotebookDisplay } from '@/api/generated/NotebookDisplay'
import { after } from '@/api/messages'
import { createNotebook, renameNotebook, saveNotebookDisplay } from '@/api/notebooks'
import { notify } from '@/components/ui/toasts'
import { i18n } from '@/i18n'
import { useDocumentsStore } from '@/stores/documents'
import { useSettingsStore } from '@/stores/settings'
import { deferredSave } from '@/utils/deferredSave'

/**
 * Notebook open in the interface, shown by a tab. Its display is `null` as
 * long as nothing was changed in it: that of the preferences applies
 * (`displayOf`).
 */
export type NotebookEntry = { kind: 'notebook' } & Notebook

export const useNotebooksStore = defineStore('notebooks', () => {
  const documents = useDocumentsStore()
  const settings = useSettingsStore()

  /**
   * Open notebooks, in the order of the tabs.
   */
  const notebooks = computed(() => documents.documents.filter((entry) => entry.kind === 'notebook'))

  /**
   * Flavor of the engine that holds their results, in whose SQL a cell reads
   * the others; `null` until read, and in a build without it.
   */
  const flavor = ref<Flavor | null>(null)

  /**
   * Reads that flavor, once for the page.
   */
  async function loadFlavor(): Promise<void> {
    flavor.value = await notebooksFlavor()
  }

  /**
   * Interface notebook built from the server's.
   *
   * @param notebook Notebook received from the server.
   */
  function received(notebook: Notebook): NotebookEntry {
    return { kind: 'notebook', ...notebook }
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

  const saves = deferredSave<number>(async (id, keepalive) => {
    const display = notebooks.value.find((entry) => entry.id === id)?.display
    if (display) {
      await saveNotebookDisplay(id, display, { keepalive })
    }
  })

  /**
   * Display of a notebook: the saved one, or that of the preferences.
   *
   * @param notebook Notebook.
   */
  function displayOf(notebook: NotebookEntry): NotebookDisplay {
    return (
      notebook.display ?? {
        width_percent: settings.notebook.widthPercent,
        cells: { open: true, size: null },
        explorer: { open: false, size: null },
        active_cell: null,
        scroll_top: 0,
      }
    )
  }

  /**
   * Changes the display of a notebook, saved shortly after.
   *
   * @param notebook Notebook.
   * @param change What changes in it.
   */
  function changeDisplay(notebook: NotebookEntry, change: Partial<NotebookDisplay>): void {
    notebook.display = { ...displayOf(notebook), ...change }
    saves.schedule(notebook.id)
  }

  /**
   * Saves at once the display of a notebook if a save waits for its delay.
   *
   * @param id Id of the notebook.
   */
  async function flush(id: number): Promise<void> {
    await saves.flush(id)
  }

  return {
    flavor,
    loadFlavor,
    notebooks,
    received,
    create,
    rename,
    displayOf,
    changeDisplay,
    flush,
  }
})
