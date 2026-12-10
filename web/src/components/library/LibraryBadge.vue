<!--
  Badge of the library: a pill in its hue (`--hue-*` of the theme), as the
  badges of the engines. Its default slot replaces the name (the text part
  of `TagsInput`), its `action` slot follows the name (the cross that takes
  it off, in `LibraryBadgeInput`).
-->
<script setup lang="ts">
import type { BadgeHue } from '@/api/generated/BadgeHue'

import UiBadge from '@/components/ui/UiBadge.vue'

defineProps<{
  /**
   * Name of the badge.
   */
  name: string
  /**
   * Its hue.
   */
  hue: BadgeHue
}>()
</script>

<template>
  <ui-badge class="library-badge text-xs" :style="{ '--hue': `var(--hue-${hue})` }">
    <slot>{{ name }}</slot>
    <template v-if="$slots.action" #icon>
      <span class="order-last inline-flex"><slot name="action" /></span>
    </template>
  </ui-badge>
</template>

<style scoped>
/* Pill in the hue of the badge, on a background tinted with it. */
.library-badge {
  background: color-mix(in oklab, var(--hue) 14%, transparent);
  color: var(--hue);
}
</style>
