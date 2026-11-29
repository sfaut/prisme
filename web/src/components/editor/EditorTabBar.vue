<!--
  Bar of the editor tabs, at the very top of the work area: one tab per open
  SQL editor, each with its connection, its session and its result tabs
  (`EditorView`).

  - Progress dot and bar of the editor's last batch of queries, as those
    of a result tab, from its first run on.
  - Label: the name given by the user, otherwise the name of the editor's
    connection; a double click renames it (`DocumentTabLabel`).
  - Cross (or middle click): asks to close the editor (`close`); it can
    be reopened until its purge (the days set in the preferences) from the
    "Rouvrir" menu, which gives the dates and the time left of each one.
  - Dragging a tab moves it, like a column of the grid.
  - At the right end, the button that reopens a closed editor.

  To place in the Reka UI `TabsRoot` that holds the editors (`App.vue`).
-->
<script setup lang="ts">
import { History } from '@lucide/vue'
import { TabsList } from 'reka-ui'
import { computed } from 'vue'

import { useConnectionsStore } from '@/stores/connections'
import { type EditorEntry, useEditorsStore } from '@/stores/editors'

import {
  closedEditorDetails,
  closedEditorExcerpt,
  closedEditorPreview,
} from '@/components/editor/closedEditor'
import DocumentTab from '@/components/tab/DocumentTab.vue'
import DocumentTabLabel from '@/components/tab/DocumentTabLabel.vue'
import { movedItems, useTabDrag } from '@/components/tab/tabDrag'
import UiButton from '@/components/ui/UiButton.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import type { MenuItem } from '@/components/ui/menuItem'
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
 * Choices of the "Rouvrir" menu: the closed editors not purged yet, on three
 * lines: the name of the tab, an excerpt of its query (its first lines in the
 * tooltip), then its dates and the time left before its purge.
 */
const reopenItems = computed<MenuItem[]>(() => {
  if (editors.closed.length === 0) {
    return [{ label: 'Aucun éditeur fermé à rouvrir', icon: History, disabled: true }]
  }
  const now = Date.now()
  return editors.closed.map((editor) => {
    const preview = closedEditorPreview(editor.sql)
    return {
      label: editor.name.length > 50 ? `${editor.name.slice(0, 50)}…` : editor.name,
      icon: History,
      excerpt: closedEditorExcerpt(editor.sql) || 'Requête vide',
      hint: preview === '' ? undefined : { title: preview },
      description: closedEditorDetails(editor, now),
      onSelect: () => void editors.reopen(editor.id),
    }
  })
})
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
        :progress="editors.progress[editor.id]?.progress"
        :fraction="editors.progress[editor.id]?.fraction"
        close-label="Fermer l’éditeur"
        :close-tooltip="{ title: 'Fermer l’éditeur', description: 'Rouvrable jusqu’à sa purge' }"
        @close="emit('close', editor.id)"
      >
        <document-tab-label
          :name="editor.name === '' ? null : editor.name"
          :default-label="defaultLabel(editor.connectionId)"
          @rename="(name) => rename(editor, name)"
        />
      </document-tab>
    </tabs-list>
    <div class="flex flex-1 items-center justify-end">
      <ui-dropdown-menu :items="reopenItems">
        <ui-button
          :icon="History"
          variant="ghost"
          small
          aria-label="Rouvrir un éditeur fermé"
          v-tooltip="{
            title: 'Rouvrir un éditeur fermé',
            description: 'Éditeurs fermés, pas encore purgés',
          }"
          @click="editors.loadClosed()"
        />
      </ui-dropdown-menu>
    </div>
  </div>
</template>
