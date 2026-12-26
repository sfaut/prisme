/**
 * SQL editors among the open documents (`documents.ts`): their text, their
 * connection, and the state of their session.
 *
 * The text is saved on the server side as it is typed, after the delay of the
 * settings of the user (`editor_save_ms`, 1 s by default) since the last
 * change, the connection as soon as it changes, both with the name. Each
 * editor view reads its saved result tabs again when the page opens.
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
import { useDocumentsStore } from '@/stores/documents'
import { useExplorerStore } from '@/stores/explorer'
import { useEditorDisplaysStore } from '@/stores/editorDisplays'
import { useSettingsStore } from '@/stores/settings'

import { createEditor, updateEditor } from '@/api/editors'
import type { Editor } from '@/api/generated/Editor'
import type { Namespace } from '@/api/generated/Namespace'
import { after, flatText } from '@/api/messages'
import { i18n } from '@/i18n'

/**
 * Editor open in the interface.
 */
export interface EditorEntry {
  /**
   * Kind of the document.
   */
  kind: 'editor'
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
 * Name of an editor's pending text save, for the synchronisation state.
 *
 * @param id Id of the editor.
 */
function editorKey(id: number): string {
  return `editor:${id}`
}

export const useEditorsStore = defineStore('editors', () => {
  const documents = useDocumentsStore()

  /**
   * Open editors, in the order of the tabs.
   */
  const editors = computed(() => documents.documents.filter((entry) => entry.kind === 'editor'))

  /**
   * Active editor, `null` before loading.
   */
  const active = computed(() => find(documents.activeId))

  /**
   * Open editor `id`, `null` if it is not open.
   *
   * @param id Id of the editor.
   */
  function find(id: number | null): EditorEntry | null {
    return editors.value.find((editor) => editor.id === id) ?? null
  }

  /**
   * Is a transaction open on the session of each document, on one of them for
   * a notebook? Told by its view.
   */
  const transactions = ref<Record<number, boolean>>({})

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
   * Interface editor built from the server's, its display handed over to
   * the displays store.
   *
   * @param editor Editor received from the server.
   */
  function received(editor: Editor): EditorEntry {
    useEditorDisplaysStore().seed(editor.id, editor.display)
    return {
      kind: 'editor',
      id: editor.id,
      name: editor.name,
      connectionId: editor.connection_id,
      sql: editor.sql,
      saved: editor.saved,
    }
  }

  /**
   * Creates an editor after the others and makes it active.
   *
   * @param connectionId Initial connection, `null` for none.
   * @param namespace Namespace its session opens on (`USE`), empty for that of the connection.
   */
  async function create(connectionId: number | null, namespace: Namespace = []): Promise<void> {
    documents.add(received(await createEditor(connectionId, namespace)))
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
    const editor = find(id)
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
          after(i18n.global.t('app.editor_save_failed', { name: editor.name }), cause),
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
    const editor = find(id)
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
        useSettingsStore().editorSaveMs,
      ),
    )
  }

  /**
   * Changes the connection of an editor.
   *
   * @param id Id of the editor.
   * @param connectionId Connection, `null` for none.
   */
  async function setConnection(id: number, connectionId: number | null): Promise<void> {
    const editor = find(id)
    if (editor && editor.connectionId !== connectionId) {
      editor.connectionId = connectionId
      await save(id)
    }
  }

  /**
   * Saves at once what an editor that closes still has to save: its text,
   * and its display, which comes back when it is reopened.
   *
   * @param id Id of the editor.
   */
  async function flush(id: number): Promise<void> {
    if (timers.has(id)) {
      await save(id)
    }
    await useEditorDisplaysStore().flush(id)
  }

  /**
   * Forgets what the page keeps of an editor closed.
   *
   * @param id Id of the editor.
   */
  function forget(id: number): void {
    useEditorDisplaysStore().forget(id)
    useExplorerStore().forget(id)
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
    active,
    transactions,
    inTransaction,
    received,
    create,
    setSql,
    setConnection,
    save,
    flush,
    forget,
  }
})
