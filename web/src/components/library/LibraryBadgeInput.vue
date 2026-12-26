<!--
  Field of the badges of a document, in its card: the badges stand in the
  field itself, before the text being typed (`TagsInput` of Reka UI).

  - Enter, a comma, a semicolon or leaving the field adds the name typed
    (a paste adds each name between commas or semicolons), its blanks
    cleaned, once: a name already there, case and accents
    ignored, is not added again.
  - The cross of a badge, or Backspace in the empty field then Backspace
    again on the badge it selects, takes it off; the arrows go from badge
    to badge.
  - Under the field, the other badges of the library, those whose name
    holds the text typed, each added by a click, in place of the text
    typed: the field keeps the focus, so that leaving it does not add that
    text too. Only the badges other
    documents carry are offered: one no document carries any more is forgotten
    by the server, and offering it would show it for an instant.
-->
<script setup lang="ts">
import { X } from '@lucide/vue'
import {
  TagsInputInput,
  TagsInputItem,
  TagsInputItemDelete,
  TagsInputItemText,
  TagsInputRoot,
} from 'reka-ui'
import { computed, ref, useTemplateRef } from 'vue'

import type { LibraryBadge as Badge } from '@/api/generated/LibraryBadge'

import LibraryBadge from './LibraryBadge.vue'
import { folded } from './libraryView'

const props = defineProps<{
  /**
   * Badges of the library, for their hues; a new name takes the blue until saved.
   */
  known: Badge[]
  /**
   * Badges offered under the field, when the document does not carry them.
   */
  offered: Badge[]
}>()

/**
 * Names of the badges of the document.
 */
const badges = defineModel<string[]>({ required: true })

/**
 * Text being typed in the field.
 */
const typed = ref('')

/**
 * Field where the names are typed.
 */
const input = useTemplateRef<{ $el: HTMLInputElement }>('input')

/**
 * Hue of each known badge, by folded name.
 */
const hues = computed(() => new Map(props.known.map((badge) => [folded(badge.name), badge.hue])))

/**
 * Offered badges the document does not carry, those whose name holds the text typed.
 */
const suggestions = computed(() => {
  const carried = new Set(badges.value.map(folded))
  const search = folded(typed.value.trim())
  return props.offered.filter(
    (badge) => !carried.has(folded(badge.name)) && folded(badge.name).includes(search),
  )
})

/**
 * Adds an offered badge in place of the text typed.
 *
 * @param name Name of the badge.
 */
function choose(name: string): void {
  if (input.value !== null) {
    input.value.$el.value = ''
  }
  change([...badges.value, name])
}

/**
 * Takes the names of the field: blanks cleaned, empty and repeated names left out.
 *
 * @param names Names, the last one possibly just typed.
 */
function change(names: string[]): void {
  const kept: string[] = []
  for (const name of names) {
    const cleaned = name.trim().replace(/\s+/gu, ' ')
    if (cleaned !== '' && !kept.some((item) => folded(item) === folded(cleaned))) {
      kept.push(cleaned)
    }
  }
  typed.value = ''
  if (JSON.stringify(kept) !== JSON.stringify(badges.value)) {
    badges.value = kept
  }
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <tags-input-root
      :model-value="badges"
      :delimiter="/[,;]/"
      add-on-paste
      add-on-blur
      class="flex min-h-8 w-full flex-wrap items-center gap-x-1 rounded-control border border-line bg-surface px-1 data-focused:outline-(length:--focus-width) data-focused:outline-offset-(--focus-offset) data-focused:outline-primary"
      @update:model-value="(names) => change(names as string[])"
    >
      <!-- Each item stands in a row of h-7: the badges keep their distance from the border and from
           the next row, whether a row holds the text typed or not. -->
      <tags-input-item
        v-for="badge in badges"
        :key="badge"
        :value="badge"
        class="group flex h-7 items-center"
      >
        <library-badge
          :name="badge"
          :hue="hues.get(folded(badge)) ?? 'blue'"
          class="group-data-[state=active]:outline-(length:--focus-width) group-data-[state=active]:outline-(color:--hue)"
        >
          <tags-input-item-text />
          <template #action>
            <tags-input-item-delete
              class="inline-flex cursor-pointer items-center"
              :aria-label="$t('library.badge.remove', { badge })"
            >
              <x class="size-3" aria-hidden="true" />
            </tags-input-item-delete>
          </template>
        </library-badge>
      </tags-input-item>
      <tags-input-input
        ref="input"
        :max-length="50"
        :placeholder="badges.length === 0 ? $t('library.badge.add_placeholder') : ''"
        :aria-label="$t('library.badge.add_placeholder')"
        class="h-7 min-w-24 flex-1 bg-transparent px-2 text-base text-fg-strong outline-none placeholder:text-fg-faint"
        @input="typed = ($event.target as HTMLInputElement).value"
      />
    </tags-input-root>
    <div v-if="suggestions.length > 0" class="flex flex-wrap gap-1">
      <button
        v-for="badge in suggestions"
        :key="badge.id"
        type="button"
        class="cursor-pointer rounded-full opacity-60 hover:opacity-100"
        :aria-label="$t('library.badge.add', { badge: badge.name })"
        @mousedown.prevent
        @click="choose(badge.name)"
      >
        <library-badge :name="badge.name" :hue="badge.hue" />
      </button>
    </div>
  </div>
</template>
