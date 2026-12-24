/**
 * Extensions of the engines of the connections, read and kept in memory,
 * common to all the editors as the catalogs (`docs/roadmaps/DUCKDB.md`,
 * decision 53). Nothing shows them yet: their place in the interface is
 * still open (`docs/ideas/EXTENSIONS.md`).
 */

import { defineStore } from 'pinia'
import { ref } from 'vue'

import { connectionExtensions } from '@/api/extensions'
import type { ExtensionsList } from '@/api/generated/ExtensionsList'

export const useExtensionsStore = defineStore('extensions', () => {
  /**
   * Extensions of each connection read, by id; `null` while they are read
   * for the first time.
   */
  const lists = ref<Record<number, ExtensionsList | null>>({})

  /**
   * Reads the extensions of a connection, unless they are in memory.
   *
   * @param connectionId Id of the connection.
   * @param refresh Reads them again even if they are in memory.
   * @param editorId Editor whose navigator reads them, `null` outside the editors.
   * @throws {ApiError} If the source cannot be reached.
   */
  async function load(
    connectionId: number,
    refresh: boolean,
    editorId: number | null,
  ): Promise<void> {
    const previous = lists.value[connectionId]
    if (!refresh && previous !== undefined) {
      return
    }
    lists.value[connectionId] ??= null
    try {
      lists.value[connectionId] = await connectionExtensions(connectionId, editorId)
    } catch (failure) {
      // Nothing readable: the next opening of the source tries again.
      if (previous === undefined) {
        delete lists.value[connectionId]
      }
      throw failure
    }
  }

  /**
   * Extensions of a connection: `undefined` if never read, `null` while
   * they are read for the first time.
   *
   * @param connectionId Id of the connection.
   */
  function extensionsOf(connectionId: number): ExtensionsList | null | undefined {
    return lists.value[connectionId]
  }

  return { lists, load, extensionsOf }
})
