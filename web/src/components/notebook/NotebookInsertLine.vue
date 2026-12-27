<!--
  Insertion line between the cells, before the first and after the last
  (`docs/roadmaps/NOTEBOOK.md`, decision 30): a round button at rest;
  hovering or focusing it offers SQL, Markdown, HTML and a chart, and one click
  inserts the cell there. A notebook without a cell shows the choices
  at once. The line also shows where a cell being moved would go. Between two
  folded cells, which touch, it takes no room: it shows on their border.
-->
<script setup lang="ts">
import { Plus } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { CellKind } from '@/api/generated/CellKind'

defineProps<{
  /**
   * Is it the only line, in a notebook without a cell?
   */
  alone: boolean
  /**
   * Is it between two folded cells, that touch?
   */
  joined: boolean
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

const { t } = useI18n()

/**
 * Kinds of cell offered: the names are those of the languages.
 */
const kinds = computed<{ kind: CellKind; name: string }[]>(() => [
  { kind: 'sql', name: 'SQL' },
  { kind: 'markdown', name: 'Markdown' },
  { kind: 'html', name: 'HTML' },
  { kind: 'chart', name: t('notebook.kind.chart') },
])
</script>

<template>
  <div
    class="insert-line relative flex items-center justify-center"
    :class="joined ? 'z-1 h-0' : 'h-10'"
    :data-joined="joined || undefined"
    :data-alone="alone || undefined"
    :data-target="target || undefined"
  >
    <span
      v-if="!joined"
      class="rest relative flex size-6 items-center justify-center rounded-full border border-line bg-surface text-fg-secondary"
      aria-hidden="true"
    >
      <Plus class="size-4" />
    </span>
    <div class="kinds relative flex gap-2" role="group" :aria-label="$t('notebook.insert')">
      <button
        v-for="{ kind, name } in kinds"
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

/* Its room comes and goes with the folding of the cells around it. */
.insert-line {
  transition: height var(--default-transition-duration) var(--default-transition-timing-function);
}

@media (prefers-reduced-motion: reduce) {
  .insert-line {
    transition: none;
  }
}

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

/* Between two cells that touch: the pointer stays a moment on their border to
   show the line, which crossing the rows does not, and the hidden choices let
   it through to the cells. */
.insert-line[data-joined] {
  &::after {
    content: '';
    position: absolute;
    inset-inline: 0;
    block-size: --spacing(2);
  }

  &:hover:not(:focus-within, [data-target])::before,
  &:hover:not(:focus-within) .kinds {
    animation: settle 0.25s step-end;
  }

  & .kinds {
    position: absolute;
    z-index: 1;
  }

  &:not(:hover, :focus-within) .kinds {
    pointer-events: none;
  }
}

@keyframes settle {
  from {
    visibility: hidden;
  }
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
