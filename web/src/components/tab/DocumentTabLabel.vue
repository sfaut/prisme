<!--
  Label of a tab, which can be renamed: a double click makes it editable,
  Enter confirms, Escape cancels, an empty name (or the default label) gives
  back the default label. A refused name (`refusal`) shows its reason after
  the field. Used by the tabs of the documents and of the results. The field
  keeps the size of the label's text, and its width follows the name typed,
  within the tab: renaming moves neither the text nor the tab's height.
  The field is 5 steps high, under the line height of its text: its focus
  ring, which goes beyond it, keeps its distance from the top and bottom
  edges of the tab, and stays inside the tab list, which scrolls and clips
  what goes beyond it.
-->
<script setup lang="ts">
import { useTemplateRef } from 'vue'

import { vTooltip } from '@/components/ui/tooltip'

import { useInlineRename } from './inlineRename'

// The classes given go to the label, and to the field that takes its place.
defineOptions({ inheritAttrs: false })

const props = defineProps<{
  /**
   * Name given by the user, `null` for the default label.
   */
  name: string | null
  /**
   * Default label, without a given name.
   */
  defaultLabel: string
  /**
   * Why a name is refused as it is typed, `null` for a name accepted; without
   * it, every name is.
   */
  refusal?: (name: string) => string | null
}>()

const emit = defineEmits<{
  /**
   * The user renames the tab; `null` gives back the default label.
   */
  rename: [name: string | null]
}>()

const { editing, draft, refused, start, cancel, confirm, leave } = useInlineRename({
  shown: () => props.name ?? props.defaultLabel,
  defaultName: () => props.defaultLabel,
  refusal: (name) => props.refusal?.(name) ?? null,
  input: useTemplateRef<HTMLInputElement>('input'),
  rename: (name) => emit('rename', name),
})
</script>

<template>
  <input
    v-if="editing"
    v-bind="$attrs"
    ref="input"
    v-model="draft"
    :aria-label="$t('tab.rename.label')"
    :aria-invalid="refused !== null"
    class="field-sizing-content h-5 max-w-full min-w-24 rounded-tab border border-line bg-surface px-2 text-base text-fg-strong focus-visible:outline-(length:--focus-width) focus-visible:outline-offset-(--focus-offset) focus-visible:outline-primary"
    @blur="leave"
    @keydown.stop
    @keydown.enter.prevent="confirm"
    @keydown.escape.prevent="cancel"
    @mousedown.stop
  />
  <span
    v-if="editing && refused !== null"
    role="status"
    class="text-sm whitespace-nowrap text-error"
    >{{ refused }}</span
  >
  <span
    v-if="!editing"
    v-bind="$attrs"
    class="truncate text-trim"
    v-tooltip="{ title: $t('tab.rename.title'), description: $t('tab.rename.description') }"
    @dblclick="start"
  >
    {{ name ?? defaultLabel }}
  </span>
</template>
