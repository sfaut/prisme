<!--
  Left column of the library: the views (every saved document, the drafts),
  the tree of the folders under their root "Mes documents", then the badges.
  Each entry shows its place and counts its documents. The root and the
  folders take the documents and folders dropped on them.
-->
<script setup lang="ts">
import { FilePen, Folder, FolderOpen, Library } from '@lucide/vue'
import { computed } from 'vue'

import { useLibraryStore } from '@/stores/library'

import LibraryTreeFolder from './LibraryTreeFolder.vue'
import { useFolderDrop } from './libraryDrag'
import { type LibraryPlace, rootName, childFolders, folderCount } from './libraryView'

const store = useLibraryStore()

/**
 * Folders at the root, in the order of their names.
 */
const roots = computed(() => childFolders(store.library?.folders ?? [], null))

/**
 * Number of documents of each view and badge.
 */
const counts = computed(() => {
  const documents = store.library?.documents ?? []
  const saved = documents.filter((entry) => entry.saved)
  return {
    all: saved.length,
    drafts: documents.length - saved.length,
    root: store.library ? folderCount(store.library, null) : 0,
    badges: new Map(
      (store.library?.badges ?? []).map((badge) => [
        badge.id,
        saved.filter((entry) => entry.badges.includes(badge.id)).length,
      ]),
    ),
  }
})

/**
 * Is a place the one shown?
 *
 * @param place Place of an entry.
 */
function isCurrent(place: LibraryPlace): boolean {
  const shown = store.place
  return (
    shown.kind === place.kind && (!('id' in shown) || !('id' in place) || shown.id === place.id)
  )
}

const rootDrop = useFolderDrop(() => null)
const rootOver = rootDrop.over

/**
 * Classes of an entry of the tree.
 */
const ENTRY =
  'flex h-8 w-full cursor-pointer items-center gap-2 rounded-control px-2 text-start hover:bg-surface-sunken'

/**
 * Classes of the entry of the place shown.
 */
const CURRENT = 'bg-surface-strong text-fg-strong'
</script>

<template>
  <nav
    class="flex flex-col gap-4 overflow-y-auto border-e border-line p-3"
    :aria-label="$t('library.tree.label')"
  >
    <ul class="flex flex-col">
      <li>
        <button
          type="button"
          :class="[ENTRY, { [CURRENT]: isCurrent({ kind: 'all' }) }]"
          @click="store.goTo({ kind: 'all' })"
        >
          <library class="size-5 shrink-0 text-fg-secondary" aria-hidden="true" />
          <span class="flex-1">{{ $t('library.all') }}</span>
          <span class="text-sm text-fg-faint">{{ counts.all }}</span>
        </button>
      </li>
      <li>
        <button
          type="button"
          :class="[ENTRY, { [CURRENT]: isCurrent({ kind: 'drafts' }) }]"
          @click="store.goTo({ kind: 'drafts' })"
        >
          <file-pen class="size-5 shrink-0 text-fg-secondary" aria-hidden="true" />
          <span class="flex-1">{{ $t('library.drafts') }}</span>
          <span class="text-sm text-fg-faint">{{ counts.drafts }}</span>
        </button>
      </li>
    </ul>
    <section class="flex flex-col gap-1" aria-labelledby="library-folders">
      <h3 id="library-folders" class="px-2 text-sm text-fg-secondary">
        {{ $t('library.folders') }}
      </h3>
      <ul class="flex flex-col">
        <li>
          <button
            type="button"
            :class="[
              ENTRY,
              { [CURRENT]: isCurrent({ kind: 'folder', id: null }), 'bg-primary/15': rootOver },
            ]"
            @click="store.goTo({ kind: 'folder', id: null })"
            @dragover="rootDrop.onDragover"
            @dragleave="rootDrop.onDragleave"
            @drop="rootDrop.onDrop"
          >
            <component
              :is="isCurrent({ kind: 'folder', id: null }) ? FolderOpen : Folder"
              class="size-5 shrink-0 text-fg-secondary"
              aria-hidden="true"
            />
            <span class="flex-1">{{ rootName() }}</span>
            <span class="text-sm text-fg-faint">{{ counts.root }}</span>
          </button>
        </li>
        <library-tree-folder v-for="folder in roots" :key="folder.id" :folder="folder" :depth="1" />
      </ul>
    </section>
    <section
      v-if="(store.library?.badges.length ?? 0) > 0"
      class="flex flex-col gap-1"
      aria-labelledby="library-badges"
    >
      <h3 id="library-badges" class="px-2 text-sm text-fg-secondary">
        {{ $t('library.badges') }}
      </h3>
      <ul class="flex flex-col">
        <li v-for="badge in store.library?.badges" :key="badge.id">
          <button
            type="button"
            :class="[ENTRY, { [CURRENT]: isCurrent({ kind: 'badge', id: badge.id }) }]"
            @click="store.goTo({ kind: 'badge', id: badge.id })"
          >
            <span class="flex size-5 shrink-0 items-center justify-center" aria-hidden="true">
              <span
                class="size-2 rounded-full"
                :style="{ background: `var(--hue-${badge.hue})` }"
              />
            </span>
            <span class="min-w-0 flex-1 break-words">{{ badge.name }}</span>
            <span class="text-sm text-fg-faint">{{ counts.badges.get(badge.id) ?? 0 }}</span>
          </button>
        </li>
      </ul>
    </section>
  </nav>
</template>
