<!--
  Title of a notebook, renamed in place (`useInlineRename`), by a double click
  or by the pencil shown on hover and on focus. A forbidden character is
  refused as it is typed, with a message that names it.
-->
<script setup lang="ts">
import { Pencil } from '@lucide/vue'
import { useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import { useInlineRename } from '@/components/tab/inlineRename'
import UiButton from '@/components/ui/UiButton.vue'

import { nameRefusal } from './notebookName'

const props = defineProps<{
  /**
   * Name of the notebook.
   */
  name: string
}>()

const emit = defineEmits<{
  /**
   * The user renames the notebook.
   */
  rename: [name: string]
}>()

const { t } = useI18n()

const { editing, draft, refused, start, cancel, confirm, leave } = useInlineRename({
  shown: () => props.name,
  defaultName: () => t('notebook.new_notebook'),
  refusal: nameRefusal,
  input: useTemplateRef<HTMLInputElement>('input'),
  rename: (name) => emit('rename', name ?? t('notebook.new_notebook')),
})
</script>

<template>
  <div v-if="editing" class="flex h-7 min-w-0 items-center gap-3">
    <input
      ref="input"
      v-model="draft"
      maxlength="100"
      :aria-label="$t('notebook.name')"
      :aria-invalid="refused !== null"
      class="field-sizing-content h-7 max-w-full min-w-24 rounded-control border border-line bg-surface px-2 text-xl font-semibold text-fg-strong focus-visible:outline-(length:--focus-width) focus-visible:outline-offset-(--focus-offset) focus-visible:outline-primary"
      @blur="leave"
      @keydown.enter.prevent="confirm"
      @keydown.escape.prevent="cancel"
    />
    <span role="status" class="text-sm text-error">{{ refused }}</span>
  </div>
  <div v-else class="group flex h-7 min-w-0 items-center gap-1">
    <h2 class="cursor-text truncate text-xl font-semibold text-fg-strong" @dblclick="start">
      {{ name }}
    </h2>
    <ui-button
      :icon="Pencil"
      variant="ghost"
      small
      class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
      :aria-label="$t('notebook.rename')"
      @click="start"
    />
  </div>
</template>
