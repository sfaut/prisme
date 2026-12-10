<!--
  Badge of the library: a pill in its hue (`--hue-*` of the theme), as the
  badges of the engines. In the card of an editor, `removable` adds the
  cross that takes it off.
-->
<script setup lang="ts">
import { X } from '@lucide/vue'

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
  /**
   * With a cross that takes it off.
   */
  removable?: boolean
}>()

const emit = defineEmits<{
  /**
   * The cross is clicked.
   */
  remove: []
}>()
</script>

<template>
  <ui-badge class="library-badge text-xs" :style="{ '--hue': `var(--hue-${hue})` }">
    {{ name }}
    <template v-if="removable" #icon>
      <button
        type="button"
        class="order-last inline-flex cursor-pointer items-center"
        :aria-label="`Retirer le badge ${name}`"
        @click="emit('remove')"
      >
        <x class="size-3" aria-hidden="true" />
      </button>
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
