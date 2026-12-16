/**
 * Open SQL editors (tabs at the top of the screen) and active editor.
 *
 * Everything is saved on the server side: the text as it is typed, after the
 * delay of the settings of the user (`editor_save_ms`, 1 s by default) since
 * the last change, the name, the connection and the order as soon as they
 * change. When
 * the page opens, the editors come back (each editor view reads its saved result
 * tabs again); the active editor is remembered in the browser. There is
 * always at least one open editor.
 *
 * A refused save of an editor shows as an error toast with its cause, which
 * the debug log of the console keeps too (`notify`): once per series of
 * failures with the same cause, until a save of the editor succeeds.
 *
 * The store also knows which editors have a transaction open on their
 * session, as their views tell it: closing such a session rolls the
 * transaction back, which the interface confirms first.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { errorMessage } from '@/api/errorMessage'
import { clearPending, markPending } from '@/api/sync'
import { notify } from '@/components/ui/toasts'
import type { BatchProgress } from '@/api/querySession/selectors'
import { useExplorerStore } from '@/stores/explorer'
import { useEditorDisplaysStore } from '@/stores/editorDisplays'
import { useSettingsStore } from '@/stores/settings'
import { useUserDisplayStore } from '@/stores/userDisplay'

import {
  closeEditor,
  createEditor,
  listEditors,
  reopenEditor,
  reorderEditors,
  updateEditor,
} from '@/api/editors'
import type { Editor } from '@/api/generated/Editor'
import type { Namespace } from '@/api/generated/Namespace'
import { after, flatText } from '@/api/messages'

/**
 * Editor open in the interface.
 */
export interface EditorEntry {
  /**
   * Id of the editor.
   */
  id: number
  /**
   * Name of the editor, never empty: the connection name when its user gave none.
   */
  name: string
  /**
   * Connection of the editor, `null` as long as none is chosen.
   */
  connectionId: number | null
  /**
   * SQL text.
   */
  sql: string
  /**
   * Saved in the library: kept when closed. `false` for a draft, purged
   * after its closing.
   */
  saved: boolean
}

/**
 * Delay between the last change of the text and its save, in milliseconds,
 * until the settings of the user are read: the default of the server.
 */
export const DEFAULT_SAVE_DELAY_MS = 1000

/**
 * Name of an editor's pending text save, for the synchronisation state.
 *
 * @param id Id of the editor.
 */
function editorKey(id: number): string {
  return `editor:${id}`
}

/**
 * Interface editor built from the server's.
 *
 * @param editor Editor received from the server.
 */
function entryOf(editor: Editor): EditorEntry {
  return {
    id: editor.id,
    name: editor.name,
    connectionId: editor.connection_id,
    sql: editor.sql,
    saved: editor.saved,
  }
}

export const useEditorsStore = defineStore('editors', () => {
  /**
   * Open editors, in the order of the tabs.
   */
  const editors = ref<EditorEntry[]>([])

  /**
   * Id of the active editor, `null` before loading.
   */
  const activeId = ref<number | null>(null)

  /**
   * Is a transaction open on each editor's session? Told by its view.
   */
  const transactions = ref<Record<number, boolean>>({})

  /**
   * Progress of the last batch of each editor's session, `null` before its
   * first query. Told by its view, shown by its tab.
   */
  const progress = ref<Record<number, BatchProgress | null>>({})

  /**
   * Open editors on a connection whose session has a transaction open.
   *
   * @param connectionId Id of the connection.
   */
  function inTransaction(connectionId: number): EditorEntry[] {
    return editors.value.filter(
      (editor) => editor.connectionId === connectionId && transactions.value[editor.id] === true,
    )
  }

  /**
   * Pending text saves, by editor.
   */
  const timers = new Map<number, ReturnType<typeof setTimeout>>()

  /**
   * Cause of the last refused save of each editor, already shown: the next
   * failures with the same cause show no new toast.
   */
  const reported = new Map<number, string>()

  /**
   * Active editor, `null` before loading.
   */
  const active = computed(
    () => editors.value.find((editor) => editor.id === activeId.value) ?? null,
  )

  /**
   * Interface editor built from the server's, its display handed over to
   * the displays store.
   *
   * @param editor Editor received from the server.
   */
  function received(editor: Editor): EditorEntry {
    useEditorDisplaysStore().seed(editor.id, editor.display)
    return entryOf(editor)
  }

  /**
   * Makes an editor active, and remembers it with the display settings of
   * the user.
   *
   * @param id Id of the editor.
   */
  function activate(id: number): void {
    activeId.value = id
    useUserDisplayStore().display.active_editor = id
  }

  /**
   * Loads the open editors; with none, creates one.
   */
  async function load(): Promise<void> {
    editors.value = (await listEditors()).map(received)
    if (editors.value.length === 0) {
      await create(null)
      return
    }
    const remembered = useUserDisplayStore().display.active_editor
    const first = editors.value[0]!.id
    activate(editors.value.some((editor) => editor.id === remembered) ? remembered! : first)
  }

  /**
   * Creates an editor after the others and makes it active.
   *
   * @param connectionId Initial connection, `null` for none.
   * @param namespace Namespace its session opens on (`USE`), empty for that of the connection.
   */
  async function create(connectionId: number | null, namespace: Namespace = []): Promise<void> {
    const editor = await createEditor(connectionId, namespace)
    editors.value = [...editors.value, received(editor)]
    activate(editor.id)
  }

  /**
   * Saves the name, the text and the connection of an editor, immediately.
   *
   * @param id Id of the editor.
   * @param keepalive Lets the save outlive the page, for a save made as it closes.
   * @throws The refusal of the save, after its toast.
   */
  async function save(id: number, keepalive = false): Promise<void> {
    clearTimeout(timers.get(id))
    timers.delete(id)
    const editor = editors.value.find((item) => item.id === id)
    if (!editor) {
      return
    }
    markPending(editorKey(id))
    try {
      await updateEditor(
        id,
        {
          name: editor.name,
          sql: editor.sql,
          connection_id: editor.connectionId,
        },
        { keepalive },
      )
      reported.delete(id)
    } catch (failure) {
      const cause = errorMessage(failure)
      if (reported.get(id) !== flatText(cause)) {
        reported.set(id, flatText(cause))
        notify(
          after(
            `Échec de l’enregistrement de l’éditeur « ${editor.name} » dans la base locale.`,
            cause,
          ),
          'error',
        )
      }
      throw failure
    } finally {
      // A change made during the request keeps its own save pending.
      if (!timers.has(id)) {
        clearPending(editorKey(id))
      }
    }
  }

  /**
   * Saves at once the texts waiting for their delay. Called when the page is
   * hidden or closed: a save left waiting would be lost with the page.
   */
  function flushPending(): void {
    for (const id of timers.keys()) {
      save(id, true).catch(() => {
        // The failure shows in the synchronisation state (`syncState`).
      })
    }
  }

  /**
   * Changes the text of an editor; it is saved once the delay of the
   * settings has passed since the last change.
   *
   * @param id Id of the editor.
   * @param sql New text.
   */
  function setSql(id: number, sql: string): void {
    const editor = editors.value.find((item) => item.id === id)
    if (!editor || editor.sql === sql) {
      return
    }
    editor.sql = sql
    markPending(editorKey(id))
    clearTimeout(timers.get(id))
    timers.set(
      id,
      setTimeout(
        () =>
          save(id).catch(() => {
            // The failure shows in the synchronisation state (`syncState`).
          }),
        useSettingsStore().settings?.editor_save_ms ?? DEFAULT_SAVE_DELAY_MS,
      ),
    )
  }

  /**
   * Renames an editor; the server keeps the name of the connection for a blank name.
   *
   * @param id Id of the editor.
   * @param name New name.
   */
  async function rename(id: number, name: string): Promise<void> {
    const editor = editors.value.find((item) => item.id === id)
    if (editor) {
      editor.name = name
      await save(id)
    }
  }

  /**
   * Changes the connection of an editor.
   *
   * @param id Id of the editor.
   * @param connectionId Connection, `null` for none.
   */
  async function setConnection(id: number, connectionId: number | null): Promise<void> {
    const editor = editors.value.find((item) => item.id === id)
    if (editor && editor.connectionId !== connectionId) {
      editor.connectionId = connectionId
      await save(id)
    }
  }

  /**
   * Closes an editor (can be reopened until its purge); its display, saved
   * with it, comes back when it is reopened. The server deletes at once an
   * editor whose text is blank, with its results. Its neighbour becomes
   * active. The last editor closed is replaced by an empty editor.
   *
   * @param id Id of the editor.
   */
  async function close(id: number): Promise<void> {
    if (timers.has(id)) {
      await save(id)
    }
    await useEditorDisplaysStore().flush(id)
    await closeEditor(id)
    delete progress.value[id]
    useEditorDisplaysStore().forget(id)
    useExplorerStore().forget(id)
    const index = editors.value.findIndex((editor) => editor.id === id)
    editors.value = editors.value.filter((editor) => editor.id !== id)
    if (editors.value.length === 0) {
      await create(null)
    } else if (activeId.value === id) {
      activate((editors.value[index] ?? editors.value[index - 1])!.id)
    }
  }

  /**
   * Puts the editors in the given order.
   *
   * @param ids Ids, from the first to the last.
   */
  async function reorder(ids: number[]): Promise<void> {
    editors.value = ids
      .map((id) => editors.value.find((editor) => editor.id === id))
      .filter((editor) => editor !== undefined)
    await reorderEditors(ids)
  }

  /**
   * Reopens a closed editor and makes it active; its view will read its result tabs again.
   *
   * @param id Id of the editor.
   */
  async function reopen(id: number): Promise<void> {
    await reopenEditor(id)
    const reopened = (await listEditors()).find((editor) => editor.id === id)
    if (reopened) {
      editors.value = [...editors.value, received(reopened)]
      activate(id)
    }
  }

  /**
   * Shows an editor of the library: active if it is open, reopened
   * otherwise.
   *
   * @param id Id of the editor.
   */
  async function show(id: number): Promise<void> {
    if (editors.value.some((editor) => editor.id === id)) {
      activate(id)
    } else {
      await reopen(id)
    }
  }

  /**
   * Takes over the card of an open editor saved in the library: its name,
   * which the server cleaned, and its state.
   *
   * @param id Id of the editor.
   * @param name Name saved.
   * @param saved Saved in the library, `false` for a draft again.
   */
  function applyCard(id: number, name: string, saved: boolean): void {
    const editor = editors.value.find((item) => item.id === id)
    if (editor) {
      editor.name = name
      editor.saved = saved
    }
  }

  // The page can close within the delay of a save: the pending texts go out first.
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      flushPending()
    }
  })
  window.addEventListener('pagehide', flushPending)

  return {
    editors,
    activeId,
    active,
    transactions,
    progress,
    inTransaction,
    activate,
    load,
    create,
    setSql,
    rename,
    setConnection,
    close,
    reorder,
    reopen,
    show,
    applyCard,
    save,
  }
})
