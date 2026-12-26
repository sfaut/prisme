<!--
  Library of the documents, one window to browse, save and change them
  (`stores/library.ts`): the search and the button that creates a folder,
  then the tree of the places (`LibraryTree`), the list of the place shown
  (`LibraryList`) and, when a document is selected, its card
  (`LibraryCard`), hidden otherwise.

  The search has the focus on opening: the arrows go through the documents
  of the list, their card shown, Enter opens the one selected. Escape hides
  the card first, then closes the window. Opening a document activates its
  tab, or reopens it, and closes the window.

  Opened by the button of the tab bar and Ctrl-K then O; saving a document
  (Ctrl-K then S) opens it on its card.
-->
<script setup lang="ts">
import { FolderPlus, Search } from '@lucide/vue'
import { computed, ref, watch } from 'vue'

import { useConnectionsStore } from '@/stores/connections'
import { useDocumentsStore } from '@/stores/documents'
import { attempt, useLibraryStore } from '@/stores/library'

import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiInput from '@/components/ui/UiInput.vue'

import LibraryCard from './LibraryCard.vue'
import LibraryList from './LibraryList.vue'
import LibraryTree from './LibraryTree.vue'
import { shownDocuments } from './libraryView'

const store = useLibraryStore()
const documents = useDocumentsStore()
const connections = useConnectionsStore()

/**
 * Search typed.
 */
const query = ref('')

// Each opening starts without a search; closing the window gives up the
// saving of a draft.
watch(
  () => store.open,
  (open) => {
    if (open) {
      query.value = ''
    } else {
      store.savingId = null
    }
  },
)

/**
 * Ids of the documents of the list, in its order, for the arrows.
 */
const listed = computed(() =>
  store.library === null
    ? []
    : shownDocuments(
        store.library,
        store.place,
        query.value,
        (id) => connections.connections.find((connection) => connection.id === id)?.name ?? '',
      ).map((entry) => entry.id),
)

/**
 * Selects the document before or after the one selected.
 *
 * @param step 1 for the next one, -1 for the previous one.
 */
function move(step: number): void {
  const ids = listed.value
  if (ids.length === 0) {
    return
  }
  const index = ids.indexOf(store.selectedId ?? -1)
  const next = index === -1 ? (step > 0 ? 0 : ids.length - 1) : index + step
  store.select(ids[Math.min(ids.length - 1, Math.max(0, next))]!)
}

/**
 * Opens a document and closes the window.
 *
 * @param id Id of the document.
 */
function open(id: number): void {
  store.open = false
  void attempt(() => documents.show(id))
}

/**
 * Escape hides the card, or stops the typing of a folder's name, before it
 * closes the window.
 *
 * @param event Escape pressed in the window.
 */
function onEscape(event: KeyboardEvent): void {
  if (store.renamingId !== null) {
    event.preventDefault()
    store.renamingId = null
  } else if (store.selectedId !== null && store.savingId === null) {
    event.preventDefault()
    store.select(null)
  }
}
</script>

<template>
  <ui-dialog
    v-model:open="store.open"
    :title="$t('library.title')"
    large
    @escape-key-down="onEscape"
  >
    <div class="flex items-center gap-3 border-b border-line px-6 py-3">
      <ui-input
        v-model="query"
        :icon="Search"
        class="flex-1"
        type="search"
        :aria-label="$t('library.search.label')"
        :placeholder="$t('library.search.placeholder')"
        @keydown.down.prevent="move(1)"
        @keydown.up.prevent="move(-1)"
        @keydown.enter.prevent="store.selectedId !== null && open(store.selectedId)"
      />
      <ui-button
        :icon="FolderPlus"
        variant="outline"
        :label="$t('library.new_folder')"
        @click="attempt(() => store.addFolder())"
      />
    </div>
    <div class="flex min-h-0 flex-1">
      <library-tree class="w-72 shrink-0" />
      <library-list :query="query" @open="open" />
      <library-card v-if="store.selected !== null" :entry="store.selected" @open="open" />
    </div>
  </ui-dialog>
</template>
