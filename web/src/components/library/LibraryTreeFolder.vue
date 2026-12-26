<!--
  Folder of the tree of the library, with its subfolders under it, which
  its chevron folds. A click shows it; it takes the documents and folders
  dropped on it (`libraryDrag.ts`), and is dragged itself into another
  folder.
-->
<script setup lang="ts">
import { ChevronDown, ChevronRight, Folder, FolderOpen } from '@lucide/vue'
import { computed, ref } from 'vue'

import type { LibraryFolder } from '@/api/generated/LibraryFolder'
import { useLibraryStore } from '@/stores/library'

import { endDrag, startDrag, useFolderDrop } from './libraryDrag'
import { childFolders, folderCount } from './libraryView'

const props = defineProps<{
  /**
   * Folder shown.
   */
  folder: LibraryFolder
  /**
   * Depth in the tree: 1 under the root.
   */
  depth: number
}>()

const store = useLibraryStore()

/**
 * Are its subfolders shown?
 */
const expanded = ref(true)

/**
 * Its subfolders, in the order of their names.
 */
/**
 * Number of documents under the folder.
 */
const count = computed(() => (store.library ? folderCount(store.library, props.folder.id) : 0))

const children = computed(() => childFolders(store.library?.folders ?? [], props.folder.id))

/**
 * Is it the place shown?
 */
const current = computed(() => store.place.kind === 'folder' && store.place.id === props.folder.id)

const drop = useFolderDrop(() => props.folder.id)
const over = drop.over
</script>

<template>
  <li class="flex flex-col">
    <div
      class="tree-row flex h-8 items-center gap-1 rounded-control pe-2 hover:bg-surface-sunken"
      :class="{ 'bg-surface-strong text-fg-strong': current, 'bg-primary/15': over }"
      :style="{ '--depth': depth }"
      draggable="true"
      @dragstart="startDrag($event, { kind: 'folder', id: folder.id })"
      @dragend="endDrag"
      @dragover="drop.onDragover"
      @dragleave="drop.onDragleave"
      @drop="drop.onDrop"
    >
      <button
        type="button"
        class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center text-fg-faint"
        :class="{ invisible: children.length === 0 }"
        :aria-label="expanded ? $t('library.collapse') : $t('library.expand')"
        :aria-expanded="expanded"
        @click="expanded = !expanded"
      >
        <component :is="expanded ? ChevronDown : ChevronRight" class="size-4" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-start"
        :aria-current="current ? 'page' : undefined"
        @click="store.goTo({ kind: 'folder', id: folder.id })"
      >
        <component
          :is="current ? FolderOpen : Folder"
          class="size-5 shrink-0 text-fg-secondary"
          aria-hidden="true"
        />
        <span class="min-w-0 flex-1 break-words">{{ folder.name }}</span>
        <span class="text-sm text-fg-faint">{{ count }}</span>
      </button>
    </div>
    <ul v-if="expanded && children.length > 0" class="flex flex-col">
      <library-tree-folder
        v-for="child in children"
        :key="child.id"
        :folder="child"
        :depth="depth + 1"
      />
    </ul>
  </li>
</template>

<style scoped>
@reference "@/assets/main.css";

/* Indent of the depth, one chevron by level. */
.tree-row {
  padding-inline-start: calc(--spacing(1) + (var(--depth) - 1) * --spacing(5));
}
</style>
