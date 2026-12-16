/**
 * Namespaces of the connections (databases of MySQL, catalogs and schemas of
 * DuckDB), read alone, without their objects: what the menu that opens an
 * editor on one of them shows (`components/top-bar/newEditorMenu.ts`).
 *
 * The list of a connection is read when that menu opens its submenu, then
 * kept: the next opening shows it at once and reads it again, to follow the
 * databases created or dropped meanwhile. A failed reading keeps its message
 * until the next one.
 */

import { defineStore } from 'pinia'
import { ref } from 'vue'

import { errorMessage } from '@/api/errorMessage'
import type { NamespaceInfo } from '@/api/generated/NamespaceInfo'
import { fetchNamespaces } from '@/api/navigator'
import { type Message } from '@/api/messages'

/**
 * Namespaces of a connection, as far as they are read.
 */
export interface ConnectionNamespaces {
  /**
   * Namespaces of the last successful reading, `null` before the first one.
   */
  list: NamespaceInfo[] | null
  /**
   * Is a reading under way?
   */
  loading: boolean
  /**
   * Message of the last reading if it failed, `null` otherwise.
   */
  error: Message | null
}

export const useNamespacesStore = defineStore('namespaces', () => {
  /**
   * Namespaces of each connection read so far, by connection id.
   */
  const byConnection = ref<Record<number, ConnectionNamespaces>>({})

  /**
   * Reads the namespaces of a connection, unless a reading is already under way. The list
   * already read stays shown meanwhile.
   *
   * @param connectionId Id of the connection.
   */
  async function load(connectionId: number): Promise<void> {
    byConnection.value[connectionId] ??= { list: null, loading: false, error: null }
    // Read back through the reactive record, so that the changes below show.
    const entry = byConnection.value[connectionId]!
    if (entry.loading) {
      return
    }
    entry.loading = true
    try {
      entry.list = (await fetchNamespaces(connectionId)).namespaces
      entry.error = null
    } catch (failure) {
      entry.error = errorMessage(failure)
    } finally {
      entry.loading = false
    }
  }

  /**
   * Namespaces of a connection, `undefined` if they have never been asked for.
   *
   * @param connectionId Id of the connection.
   */
  function of(connectionId: number): ConnectionNamespaces | undefined {
    return byConnection.value[connectionId]
  }

  return { byConnection, load, of }
})
