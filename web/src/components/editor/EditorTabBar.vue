<!--
  Bar of the editor tabs, at the very top of the work area: one tab per open
  SQL editor, each with its connection, its session and its result tabs
  (`EditorView`).

  - Progress dot and bar of the editor's last batch of queries, as those
    of a result tab, from its first run on; before it, a grey, still dot
    (`idle`), so that the first run does not widen the tab. The dot stays
    while a new batch starts, until its queries are announced.
  - Label: the name given by the user, otherwise the name of the editor's
    connection; a double click renames it (`DocumentTabLabel`). A draft,
    never saved in the library, is in italics: it is purged after its
    closing.
  - Cross (or middle click): asks to close the editor (`close`); a saved
    editor stays in the library, a draft can be reopened from it until its
    purge (the days set in the preferences).
  - Dragging a tab moves it, like a column of the grid.
  - At the right end, the buttons that save the active editor in the
    library and open the library (`LibraryDialog`), with their shortcuts.

  To place in the Reka UI `TabsRoot` that holds the editors (`App.vue`).
-->
<script setup lang="ts">
import { Library, Save } from '@lucide/vue'
import { TabsList } from 'reka-ui'

import { useConnectionsStore } from '@/stores/connections'
import { type EditorEntry, useEditorsStore } from '@/stores/editors'
import { attempt, useLibraryStore } from '@/stores/library'

import { LIBRARY_KEY, SAVE_KEY, chordLabel } from '@/components/panel/panelChord'
import DocumentTab from '@/components/tab/DocumentTab.vue'
import DocumentTabLabel from '@/components/tab/DocumentTabLabel.vue'
import { movedItems, useTabDrag } from '@/components/tab/tabDrag'
import UiButton from '@/components/ui/UiButton.vue'
import { vTooltip } from '@/components/ui/tooltip'

const emit = defineEmits<{
  /**
   * The user asks to close an editor: `App.vue` asks first for a
   * confirmation if its transaction is open.
   */
  close: [editorId: number]
}>()

const editors = useEditorsStore()
const connections = useConnectionsStore()
const library = useLibraryStore()

/**
 * Default label of an editor: the name of its connection, or "Nouvel éditeur".
 *
 * @param connectionId Connection of the editor, `null` if none.
 */
function defaultLabel(connectionId: number | null): string {
  const connection = connections.connections.find((item) => item.id === connectionId)
  return connection?.name ?? 'Nouvel éditeur'
}

/**
 * Moving an editor tab by dragging; the new order is saved.
 */
const tabDrag = useTabDrag((from, to) => {
  void editors.reorder(movedItems(editors.editors, from, to).map((editor) => editor.id))
})

/**
 * Renames an editor. Without a name, it takes the default label, that of its
 * connection: the server does the same, and no editor has an empty name.
 *
 * @param editor Targeted editor.
 * @param name New name, `null` for the default label.
 */
function rename(editor: EditorEntry, name: string | null): void {
  void editors.rename(editor.id, name ?? defaultLabel(editor.connectionId))
}

/**
 * Saves the active editor in the library: the window opens on its card.
 */
function saveActive(): void {
  const id = editors.activeId
  if (id !== null) {
    void attempt(() => library.save(id))
  }
}
</script>

<template>
  <div class="flex items-center gap-3 border-b border-line px-4 py-2">
    <tabs-list class="flex min-w-0 items-center gap-2 overflow-x-auto" aria-label="Éditeurs">
      <document-tab
        v-for="(editor, index) in editors.editors"
        :key="editor.id"
        :value="editor.id"
        :index="index"
        :count="editors.editors.length"
        :drag="tabDrag"
        :progress="editors.progress[editor.id]?.progress ?? 'idle'"
        :fraction="editors.progress[editor.id]?.fraction"
        close-label="Fermer l’éditeur"
        :close-tooltip="{
          title: 'Fermer l’éditeur',
          description: editor.saved
            ? 'Gardé dans la bibliothèque'
            : 'Brouillon, rouvrable jusqu’à sa purge',
        }"
        @close="emit('close', editor.id)"
      >
        <document-tab-label
          :class="{ italic: !editor.saved }"
          :name="editor.name === '' ? null : editor.name"
          :default-label="defaultLabel(editor.connectionId)"
          @rename="(name) => rename(editor, name)"
        />
      </document-tab>
    </tabs-list>
    <div class="flex flex-1 items-center justify-end gap-1">
      <ui-button
        :icon="Save"
        variant="ghost"
        small
        aria-label="Enregistrer l’éditeur dans la bibliothèque"
        v-tooltip="{ title: 'Enregistrer dans la bibliothèque', description: chordLabel(SAVE_KEY) }"
        @click="saveActive"
      />
      <ui-button
        :icon="Library"
        variant="ghost"
        small
        aria-label="Bibliothèque des éditeurs"
        v-tooltip="{ title: 'Bibliothèque des éditeurs', description: chordLabel(LIBRARY_KEY) }"
        @click="attempt(() => library.show())"
      />
    </div>
  </div>
</template>
