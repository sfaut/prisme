<!--
  Name of a notebook or of a cell, changed in place (`useInlineRename`), by a
  double click or by the pencil shown on hover and on focus. A name refused
  is told so as it is typed; an empty one gives back the default name.
-->
<script setup lang="ts">
import { Pencil } from '@lucide/vue'
import { useTemplateRef } from 'vue'

import { useInlineRename } from '@/components/tab/inlineRename'
import UiButton from '@/components/ui/UiButton.vue'

const props = defineProps<{
  /**
   * Name shown.
   */
  name: string
  /**
   * Name given back by an empty one.
   */
  defaultName: string
  /**
   * Why a name being typed is refused, `null` for a name accepted.
   */
  refusal: (name: string) => string | null
  /**
   * Is it the name of a cell? It is that of a table, in the code font.
   */
  cell?: boolean
}>()

const emit = defineEmits<{
  /**
   * The user gives another name.
   */
  rename: [name: string]
}>()

const { editing, draft, refused, start, cancel, confirm, leave } = useInlineRename({
  shown: () => props.name,
  defaultName: () => props.defaultName,
  refusal: (name) => props.refusal(name),
  input: useTemplateRef<HTMLInputElement>('input'),
  rename: (name) => emit('rename', name ?? props.defaultName),
})

/**
 * Font of the name of each thing.
 */
const FONT = { notebook: 'text-xl', cell: 'font-mono text-base' }
</script>

<template>
  <div v-if="editing" class="flex h-7 min-w-0 items-center gap-3">
    <input
      ref="input"
      v-model="draft"
      maxlength="100"
      :aria-label="cell ? $t('notebook.cell.name') : $t('notebook.name')"
      :aria-invalid="refused !== null"
      class="field-sizing-content h-7 max-w-full min-w-24 rounded-control border border-line bg-surface px-2 font-semibold text-fg-strong focus-visible:outline-(length:--focus-width) focus-visible:outline-offset-(--focus-offset) focus-visible:outline-primary"
      :class="FONT[cell ? 'cell' : 'notebook']"
      @blur="leave"
      @keydown.enter.prevent="confirm"
      @keydown.escape.prevent="cancel"
    />
    <span role="status" class="text-sm text-error">{{ refused }}</span>
  </div>
  <div v-else class="group flex h-7 min-w-0 items-center gap-1">
    <h2
      class="cursor-text truncate font-semibold text-fg-strong"
      :class="FONT[cell ? 'cell' : 'notebook']"
      @dblclick="start"
    >
      {{ name }}
    </h2>
    <ui-button
      :icon="Pencil"
      variant="ghost"
      small
      class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
      :aria-label="cell ? $t('notebook.cell.rename') : $t('notebook.rename')"
      @click="start"
    />
  </div>
</template>
