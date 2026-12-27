<!--
  Group of settings of a wide window: what it is about on the left, its title
  and its purpose, and its settings on the right (default slot, most often a
  `UiSettingList`). In a narrow place, the text stands above.

  The place is that of the nearest container (`@container`): the element that
  scrolls declares itself one.
-->
<script setup lang="ts">
import { useId } from 'vue'

defineProps<{
  /**
   * Subject of the group, which names its section.
   */
  title: string
  /**
   * What its settings are for, under the title.
   */
  description: string
}>()

/**
 * Id of the title, which names the section.
 */
const titleId = useId()
</script>

<template>
  <section
    class="grid gap-x-8 gap-y-3 @5xl:grid-cols-[--spacing(72)_minmax(0,1fr)]"
    :aria-labelledby="titleId"
  >
    <div class="flex flex-col gap-1">
      <h4 :id="titleId" class="font-semibold text-fg-strong">{{ title }}</h4>
      <p class="text-sm text-fg-secondary">{{ description }}</p>
    </div>
    <div class="flex min-w-0 flex-col gap-3">
      <slot />
    </div>
  </section>
</template>
