<!--
  Bar of the documents' tabs, at the very top of the work area: one tab per
  open document, whatever its kind.

  - Progress dot and bar of the last run of the document, as those of a
    result tab, from its first run on; before it, a grey, still dot
    (`idle`), so that the first run does not widen the tab. The dot stays
    while a new batch starts, until its queries are announced.
  - Icon of the kind of document, an editor or a notebook, before its label.
  - Label: the name given by the user, otherwise the default one of its
    kind, for an editor the name of its connection; a double click renames
    it (`DocumentTabLabel`). A draft, never saved in the library, is in
    italics: it is purged after its closing.
  - Cross (or middle click, or Ctrl-K then W): asks to close the document
    (`close`); a saved one stays in the library, a draft can be reopened
    from it until its purge (the days set in the preferences).
  - Dragging a tab moves it, like a column of the grid.
  - At the right end, the button that saves the active document in the
    library (`LibraryDialog`), or Ctrl-K then S. The library itself opens
    from the account menu of the top bar, or Ctrl-K then O.

  To place in the Reka UI `TabsRoot` that holds the documents (`App.vue`).
-->
<script setup lang="ts">
import { Save } from '@lucide/vue'
import { TabsList } from 'reka-ui'
import { onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'

import { useConnectionsStore } from '@/stores/connections'
import { type DocumentEntry, useDocumentsStore } from '@/stores/documents'
import { attempt, useLibraryStore } from '@/stores/library'

import {
  CLOSE_KEY,
  LIBRARY_KEY,
  SAVE_KEY,
  chordLabel,
  followChords,
} from '@/components/panel/panelChord'
import { nameRefusal } from '@/components/notebook/notebookName'
import { DOCUMENT_ICONS } from './documentIcons'
import DocumentTab from './DocumentTab.vue'
import DocumentTabLabel from './DocumentTabLabel.vue'
import { movedItems, useTabDrag } from './tabDrag'
import UiButton from '@/components/ui/UiButton.vue'
import { vTooltip } from '@/components/ui/tooltip'

const emit = defineEmits<{
  /**
   * The user asks to close a document: `App.vue` asks first for a
   * confirmation if its transaction is open.
   */
  close: [id: number]
}>()

const documents = useDocumentsStore()
const connections = useConnectionsStore()
const library = useLibraryStore()
const { t } = useI18n()

/**
 * Default label of a document: for an editor the name of its connection, or
 * "Nouvel éditeur", and "Nouveau carnet" for a notebook.
 *
 * @param entry Document.
 */
function defaultLabel(entry: DocumentEntry): string {
  if (entry.kind === 'notebook') {
    return t('notebook.new_notebook')
  }
  const connection = connections.connections.find((item) => item.id === entry.connectionId)
  return connection?.name ?? t('editor.new_editor')
}

/**
 * Text of the cross of a tab, after the kind of its document.
 *
 * @param entry Document.
 */
function closeLabel(entry: DocumentEntry): string {
  return entry.kind === 'notebook' ? t('tab.close.notebook') : t('tab.close.editor')
}

/**
 * Moving a document tab by dragging; the new order is saved.
 */
const tabDrag = useTabDrag((from, to) => {
  void documents.reorder(movedItems(documents.documents, from, to).map((entry) => entry.id))
})

/**
 * Renames a document. Without a name, it takes the default label: no document
 * has an empty name.
 *
 * @param entry Targeted document.
 * @param name New name, `null` for the default label.
 */
function rename(entry: DocumentEntry, name: string | null): void {
  void documents.rename(entry.id, name ?? defaultLabel(entry))
}

/**
 * Saves the active document in the library: the window opens on its card.
 */
function saveActive(): void {
  const id = documents.activeId
  if (id !== null) {
    void attempt(() => library.save(id))
  }
}

/**
 * Runs the action of the second key of a shortcut common to the documents.
 *
 * @param key Second key, lowercased.
 * @returns Is the key one of them?
 */
function runChord(key: string): boolean {
  switch (key) {
    case LIBRARY_KEY:
      void attempt(() => library.show())
      return true
    case SAVE_KEY:
      saveActive()
      return true
    case CLOSE_KEY:
      if (documents.activeId !== null) {
        emit('close', documents.activeId)
      }
      return true
    default:
      return false
  }
}

onUnmounted(followChords(runChord))
</script>

<template>
  <div class="flex items-center gap-3 border-b border-line px-4 py-2">
    <tabs-list class="tab-list" :aria-label="$t('tab.documents')">
      <document-tab
        v-for="(entry, index) in documents.documents"
        :key="entry.id"
        :value="entry.id"
        :index="index"
        :count="documents.documents.length"
        :drag="tabDrag"
        :progress="documents.progress[entry.id]?.progress ?? 'idle'"
        :fraction="documents.progress[entry.id]?.fraction"
        :close-label="closeLabel(entry)"
        :close-tooltip="{
          title: closeLabel(entry),
          description: entry.saved ? $t('tab.close.saved') : $t('tab.close.draft'),
          shortcut: chordLabel(CLOSE_KEY),
        }"
        @close="emit('close', entry.id)"
      >
        <component :is="DOCUMENT_ICONS[entry.kind]" class="size-4 shrink-0" aria-hidden="true" />
        <document-tab-label
          :class="{ italic: !entry.saved }"
          :name="entry.name === '' ? null : entry.name"
          :default-label="defaultLabel(entry)"
          :refusal="entry.kind === 'notebook' ? nameRefusal : undefined"
          @rename="(name) => rename(entry, name)"
        />
      </document-tab>
    </tabs-list>
    <div class="flex flex-1 items-center justify-end">
      <ui-button
        :icon="Save"
        variant="ghost"
        small
        :aria-label="$t('tab.save')"
        v-tooltip="{ title: $t('tab.save'), description: chordLabel(SAVE_KEY) }"
        @click="saveActive"
      />
    </div>
  </div>
</template>
