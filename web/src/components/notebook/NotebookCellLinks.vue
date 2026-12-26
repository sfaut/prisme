<!--
  Links of a SQL cell, beside the status of its result
  (`docs/roadmaps/NOTEBOOK.md`, decision 26): the cells it reads, and those
  that read it. A click goes to one.
-->
<script setup lang="ts">
import { inject } from 'vue'

import type { NotebookLinks } from './cellLinks'
import { GO_TO_CELL } from './goToCell'

defineProps<{
  /**
   * Id of the cell.
   */
  cellId: number
  /**
   * Links of the notebook.
   */
  links: NotebookLinks
}>()

const go = inject(GO_TO_CELL, () => {})
</script>

<template>
  <div class="flex items-center gap-4 text-sm text-fg-secondary">
    <span
      v-for="side in [
        { label: $t('notebook.links.reads'), cells: links.reads(cellId) },
        { label: $t('notebook.links.read_by'), cells: links.readers(cellId) },
      ].filter(({ cells }) => cells.length > 0)"
      :key="side.label"
      class="flex flex-wrap items-center gap-2"
    >
      {{ side.label }}
      <button
        v-for="cell in side.cells"
        :key="cell.id"
        type="button"
        class="cursor-pointer font-mono text-primary hover:underline"
        @click="go(cell.id)"
      >
        {{ cell.name }}
      </button>
    </span>
  </div>
</template>
