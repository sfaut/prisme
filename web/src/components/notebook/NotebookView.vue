<!--
  View of a notebook: its header, with its title, then the page of its cells
  (none yet).
-->
<script setup lang="ts">
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'

import NotebookTitle from './NotebookTitle.vue'

defineProps<{
  /**
   * Notebook shown.
   */
  notebook: NotebookEntry
}>()

const notebooks = useNotebooksStore()
</script>

<template>
  <section class="flex min-w-0 flex-1 flex-col" :aria-label="notebook.name">
    <header class="flex items-center gap-3 border-b border-line px-4 py-3">
      <notebook-title
        :name="notebook.name"
        @rename="(name) => notebooks.rename(notebook.id, name)"
      />
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto bg-surface-sunken" />
  </section>
</template>
