<!--
  Folder in the list of the library, above the documents of the folder
  shown: a click shows it, it takes the documents and folders dropped on it,
  and is dragged itself into another folder. Its count is that of the saved
  documents in it, its subfolders included.
-->
<script setup lang="ts">
import { Folder } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { LibraryFolder } from '@/api/generated/LibraryFolder'
import { useLibraryStore } from '@/stores/library'

import { endDrag, startDrag, useFolderDrop } from './libraryDrag'
import { folderCount } from './libraryView'

const props = defineProps<{
  /**
   * Folder shown.
   */
  folder: LibraryFolder
}>()

const store = useLibraryStore()
const { t } = useI18n()

/**
 * Count of its documents, in words.
 */
const count = computed(() => {
  const documents = store.library ? folderCount(store.library, props.folder.id) : 0
  return t('library.folder_count', { count: documents }, documents)
})

const drop = useFolderDrop(() => props.folder.id)
const over = drop.over
</script>

<template>
  <li
    class="flex cursor-pointer items-center gap-3 border-b border-line-faint px-3 py-3 hover:bg-surface-sunken"
    :class="{ 'bg-primary/15': over }"
    role="option"
    aria-selected="false"
    draggable="true"
    @click="store.goTo({ kind: 'folder', id: folder.id })"
    @dragstart="startDrag($event, { kind: 'folder', id: folder.id })"
    @dragend="endDrag"
    @dragover="drop.onDragover"
    @dragleave="drop.onDragleave"
    @drop="drop.onDrop"
  >
    <folder class="size-5 shrink-0 text-fg-secondary" aria-hidden="true" />
    <span class="min-w-0 flex-1 font-medium break-words text-fg-strong">{{ folder.name }}</span>
    <span class="text-sm text-fg-faint">{{ count }}</span>
  </li>
</template>
