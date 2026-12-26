<!--
  Insertion line between the cells, before the first and after the last
  (`docs/roadmaps/NOTEBOOK.md`, decision 30): a round button at rest;
  hovering or focusing it offers SQL, Markdown and HTML, and one click
  inserts the cell there. A notebook without a cell shows the three choices
  at once. The line also shows where a cell being moved would go.
-->
<script setup lang="ts">
import { Plus } from '@lucide/vue'

import type { CellKind } from '@/api/generated/CellKind'

defineProps<{
  /**
   * Is it the only line, in a notebook without a cell?
   */
  alone: boolean
  /**
   * Would the cell being moved go there?
   */
  target: boolean
}>()

const emit = defineEmits<{
  /**
   * The user inserts a cell there.
   */
  insert: [kind: CellKind]
}>()

/**
 * Kinds of cell offered: their names are those of the languages.
 */
const KINDS: { kind: CellKind; name: string }[] = [
  { kind: 'sql', name: 'SQL' },
  { kind: 'markdown', name: 'Markdown' },
  { kind: 'html', name: 'HTML' },
]
</script>

<template>
  <div
    class="insert-line relative flex h-10 items-center justify-center"
    :data-alone="alone || undefined"
    :data-target="target || undefined"
  >
    <span
      class="rest relative flex size-6 items-center justify-center rounded-full border border-line bg-surface text-fg-secondary"
      aria-hidden="true"
    >
      <Plus class="size-4" />
    </span>
    <div class="kinds relative flex gap-2" role="group" :aria-label="$t('notebook.insert')">
      <button
        v-for="{ kind, name } in KINDS"
        :key="kind"
        type="button"
        class="inline-flex h-8 cursor-pointer items-center gap-2 rounded-control border border-line bg-surface px-3 text-base font-medium text-fg-strong hover:border-primary hover:text-primary"
        @click="emit('insert', kind)"
      >
        <Plus class="size-4" aria-hidden="true" />
        <span class="text-trim">{{ name }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

/* The line itself, a border across the column, behind its buttons. */
.insert-line::before {
  content: '';
  position: absolute;
  inset-inline: 0;
  border-block-start: var(--line-width) solid transparent;
}

.insert-line:is(:hover, :focus-within, [data-target])::before {
  border-block-start: var(--marker-width) solid var(--color-primary);
}

/* At rest the choices are not seen, and still reached by the Tab key. */
.insert-line:not(:hover, :focus-within, [data-alone]) .kinds {
  position: absolute;
  opacity: 0;
}

.insert-line:is(:hover, :focus-within, [data-alone]) .rest {
  display: none;
}
</style>
