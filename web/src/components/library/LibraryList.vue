<!--
  Middle column of the library: the path of the place shown, then its
  folders and its documents, or the documents that match the search, wherever
  they are.

  - Path bar: each folder of the path shows it; for a folder, its name is
    typed in place (Renommer), and an empty folder is deleted.
  - A folder row shows the folder, and takes what is dropped on it.
  - A document row: its name and badges, its description with its line
    breaks and spaces (`v-text`, which the formatting of the template
    leaves alone), the two in one block trimmed to their capitals, then its
    connection, its state (open, time left before the purge of a closed
    draft, folder in a search) and its last change. A click shows its card,
    a double click opens it; a saved document is dragged to a folder.
  - While a draft is saved, it shows first, in dashes, where it will go.
  - A click beside the rows hides the card.
-->
<script setup lang="ts">
import { FileCode, Notebook, Pencil, Trash2 } from '@lucide/vue'
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { LibraryDocument } from '@/api/generated/LibraryDocument'
import { useConnectionsStore } from '@/stores/connections'
import { attempt, useLibraryStore } from '@/stores/library'
import { useSettingsStore } from '@/stores/settings'

import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'

import LibraryBadge from './LibraryBadge.vue'
import LibraryFolderRow from './LibraryFolderRow.vue'
import { formatWhen, purgeNotice } from './libraryDates'
import { endDrag, startDrag } from './libraryDrag'
import {
  rootName,
  childFolders,
  folderLabel,
  folderPath,
  searchWords,
  shownDocuments,
} from './libraryView'

const props = defineProps<{
  /**
   * Search typed.
   */
  query: string
}>()

const emit = defineEmits<{
  /**
   * The user opens a document.
   */
  open: [id: number]
}>()

const store = useLibraryStore()
const { t } = useI18n()
const connections = useConnectionsStore()
const settings = useSettingsStore()

/**
 * Icon of each kind of document.
 */
const ICONS = { editor: FileCode, notebook: Notebook }

/**
 * Connection of a document, `undefined` for none.
 *
 * @param id Id of the connection, `null` for none.
 */
function connectionOf(id: number | null) {
  return connections.connections.find((connection) => connection.id === id)
}

/**
 * Is a search typed?
 */
const searching = computed(() => searchWords(props.query).length > 0)

/**
 * Documents shown.
 */
const documents = computed(() =>
  store.library === null
    ? []
    : shownDocuments(store.library, store.place, props.query, (id) => connectionOf(id)?.name ?? ''),
)

/**
 * Folders shown above the documents: those of the folder shown, outside a search.
 */
const folders = computed(() =>
  store.place.kind === 'folder' && !searching.value
    ? childFolders(store.library?.folders ?? [], store.place.id)
    : [],
)

/**
 * Draft being saved, shown first in the folder where it will go.
 */
const saving = computed(() =>
  store.place.kind === 'folder' && !searching.value
    ? (store.library?.documents.find((entry) => entry.id === store.savingId) ?? null)
    : null,
)

/**
 * Steps of the path bar: the root then the folders, or the name of a view.
 */
const crumbs = computed<{ label: string; folderId?: number | null }[]>(() => {
  if (searching.value) {
    return [{ label: t('library.list.search') }]
  }
  const place = store.place
  switch (place.kind) {
    case 'all':
      return [{ label: t('library.all') }]
    case 'drafts':
      return [{ label: t('library.drafts') }]
    case 'badge':
      return [{ label: store.library?.badges.find((badge) => badge.id === place.id)?.name ?? '' }]
    default:
      // A folder, or the root.
      return [
        { label: rootName(), folderId: null },
        ...folderPath(store.library?.folders ?? [], place.id).map((folder) => ({
          label: folder.name,
          folderId: folder.id,
        })),
      ]
  }
})

/**
 * Folder shown, `null` at the root and in a view.
 */
const folder = computed(() => {
  const place = store.place
  return place.kind === 'folder' && !searching.value
    ? (store.library?.folders.find((item) => item.id === place.id) ?? null)
    : null
})

/**
 * Is the folder shown empty: neither folder nor document in it?
 */
const empty = computed(() => folders.value.length === 0 && documents.value.length === 0)

/**
 * Name typed for the folder shown.
 */
const typedName = ref('')

// The name of a folder is typed in place, from its current name.
watch(
  () => store.renamingId,
  (id) => {
    if (id !== null) {
      typedName.value = folder.value?.name ?? ''
    }
  },
  { immediate: true },
)

/**
 * Selects the text of the field of a folder's name as it appears: typing
 * replaces it.
 */
const vSelectOnMount = {
  mounted: (input: HTMLInputElement) => input.select(),
}

/**
 * Renames the folder shown with the name typed; an empty name, or the
 * same, keeps it.
 */
function commitName(): void {
  if (store.renamingId === null) {
    // Already done: Enter, then the field leaving the page.
    return
  }
  const renamed = folder.value
  store.renamingId = null
  const name = typedName.value.trim()
  if (renamed !== null && name !== '' && name !== renamed.name) {
    void attempt(() => store.changeFolder(renamed.id, name, renamed.parent_id))
  }
}

/**
 * Line under a document's description: its state, then its place in a
 * search.
 *
 * @param document Document.
 */
function stateOf(entry: LibraryDocument): { text: string; warning: boolean }[] {
  const state: { text: string; warning: boolean }[] = []
  if (entry.open) {
    state.push({ text: t('library.list.open'), warning: false })
  } else if (entry.purge_at !== '') {
    const notice = purgeNotice(
      entry.purge_at,
      settings.settings?.closed_editors_retention_days ?? 1,
      Date.now(),
    )
    state.push({ text: notice.text, warning: notice.soon })
  }
  if (searching.value && entry.saved) {
    state.push({
      text: folderLabel(store.library?.folders ?? [], entry.folder_id),
      warning: false,
    })
  }
  state.push({
    text: t('library.list.modified', { when: formatWhen(entry.updated_at, Date.now()) }),
    warning: false,
  })
  return state
}

/**
 * Badges of a document, in the order of their names.
 *
 * @param document Document.
 */
function badgesOf(entry: LibraryDocument) {
  return (store.library?.badges ?? []).filter((badge) => entry.badges.includes(badge.id))
}

const rows = useTemplateRef<HTMLElement[]>('rows')

// The document selected with the arrows stays in view.
watch(
  () => store.selectedId,
  async () => {
    await nextTick()
    rows.value
      ?.find((row) => row.getAttribute('aria-selected') === 'true')
      ?.scrollIntoView({ block: 'nearest' })
  },
)
</script>

<template>
  <section class="flex min-w-0 flex-1 flex-col" aria-labelledby="library-place">
    <header class="flex h-12 items-center gap-2 border-b border-line px-4">
      <h3 id="library-place" class="flex min-w-0 flex-1 flex-wrap items-center gap-1">
        <template v-for="(crumb, index) in crumbs" :key="index">
          <span v-if="index > 0" class="text-fg-faint" aria-hidden="true">›</span>
          <input
            v-if="index === crumbs.length - 1 && folder !== null && store.renamingId === folder.id"
            v-model="typedName"
            v-select-on-mount
            :aria-label="$t('library.list.folder_name')"
            maxlength="100"
            class="field-sizing-content h-7 min-w-24 rounded-control border border-line bg-surface px-2 font-semibold text-fg-strong focus-visible:outline-(length:--focus-width) focus-visible:outline-offset-(--focus-offset) focus-visible:outline-primary"
            @blur="commitName"
            @keydown.enter.prevent="commitName"
            @keydown.escape.stop.prevent="store.renamingId = null"
          />
          <button
            v-else-if="crumb.folderId !== undefined && index < crumbs.length - 1"
            type="button"
            class="cursor-pointer rounded-control px-1 text-fg-secondary hover:bg-surface-sunken hover:text-fg-strong"
            @click="store.goTo({ kind: 'folder', id: crumb.folderId })"
          >
            {{ crumb.label }}
          </button>
          <span v-else class="px-1 font-semibold text-fg-strong">{{ crumb.label }}</span>
        </template>
      </h3>
      <template v-if="folder !== null">
        <ui-button
          :icon="Pencil"
          variant="ghost"
          small
          :aria-label="$t('library.list.rename_folder')"
          @click="store.renamingId = folder.id"
        />
        <ui-button
          :icon="Trash2"
          variant="ghost"
          small
          :aria-label="$t('library.list.delete_folder')"
          :disabled="!empty"
          @click="attempt(() => store.removeFolder(folder!.id))"
        />
      </template>
    </header>
    <div class="flex flex-1 flex-col overflow-y-auto p-2" @click.self="store.select(null)">
      <ul class="flex flex-col" role="listbox" :aria-label="$t('library.list.label')">
        <library-folder-row v-for="item in folders" :key="`folder-${item.id}`" :folder="item" />
        <li
          v-if="saving !== null"
          class="flex items-center gap-3 rounded-control border border-dashed border-primary px-3 py-3"
          role="option"
          aria-selected="true"
        >
          <component
            :is="ICONS[saving.kind]"
            class="size-5 shrink-0 text-primary"
            aria-hidden="true"
          />
          <span class="text-lg font-semibold text-fg-strong italic">{{ saving.name }}</span>
        </li>
        <li
          v-for="entry in documents"
          :key="entry.id"
          ref="rows"
          class="flex cursor-pointer gap-3 border-b border-line-faint px-3 py-3"
          :class="
            entry.id === store.selectedId
              ? 'bg-primary/10 shadow-[inset_var(--marker-width)_0_0_var(--color-primary)]'
              : 'hover:bg-surface-sunken'
          "
          role="option"
          :aria-selected="entry.id === store.selectedId"
          :draggable="entry.saved"
          @click="store.select(entry.id)"
          @dblclick="emit('open', entry.id)"
          @dragstart="startDrag($event, { kind: 'document', id: entry.id })"
          @dragend="endDrag"
        >
          <component
            :is="ICONS[entry.kind]"
            class="size-5 shrink-0 text-fg-secondary"
            aria-hidden="true"
          />
          <div class="flex min-w-0 flex-1 flex-col gap-2">
            <!-- The name and its description, trimmed to their capitals: one block. -->
            <div class="flex flex-col">
              <div class="flex flex-wrap items-center gap-2">
                <span
                  class="text-lg font-semibold text-fg-strong text-trim"
                  :class="{ italic: !entry.saved }"
                >
                  {{ entry.name }}
                </span>
                <library-badge
                  v-for="badge in badgesOf(entry)"
                  :key="badge.id"
                  :name="badge.name"
                  :hue="badge.hue"
                />
              </div>
              <p
                v-if="entry.description !== ''"
                class="break-words whitespace-pre-wrap text-fg-secondary text-trim"
                v-text="entry.description"
              />
            </div>
            <div class="flex flex-wrap items-center gap-2 text-sm text-fg-faint">
              <template v-if="connectionOf(entry.connection_id)">
                <connection-flavor-badge
                  v-if="connectionOf(entry.connection_id)!.probe"
                  :flavor="connectionOf(entry.connection_id)!.probe!.flavor"
                  :version="connectionOf(entry.connection_id)!.probe!.version"
                />
                <span class="text-fg-secondary">{{ connectionOf(entry.connection_id)!.name }}</span>
              </template>
              <span
                v-for="(part, index) in stateOf(entry)"
                :key="index"
                :class="{ 'text-warning': part.warning }"
              >
                {{ part.text }}
              </span>
            </div>
          </div>
        </li>
      </ul>
      <p v-if="empty && saving === null" class="px-3 py-3 text-fg-secondary">
        {{ searching ? $t('library.list.empty_search') : $t('library.list.empty') }}
      </p>
    </div>
  </section>
</template>
