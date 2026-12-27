<!--
  Row of the settings beside a chart: the name on the left, the control on its
  right, or under it when it is wide (`stacked`). A setting changed in this
  chart is told by its weight, and by the button that undoes the change.
-->
<script setup lang="ts">
import { Undo2 } from '@lucide/vue'

import UiButton from '@/components/ui/UiButton.vue'

defineProps<{
  /**
   * Name of the setting.
   */
  label: string
  /**
   * Id of the control that the name labels; absent, the name is plain text.
   */
  for?: string
  /**
   * Is it changed in this chart?
   */
  changed?: boolean
  /**
   * Control under the name, over the whole width.
   */
  stacked?: boolean
  /**
   * Narrow control, a switch: the name takes the room it leaves.
   */
  narrow?: boolean
}>()

const emit = defineEmits<{
  /**
   * Give the setting its value back.
   */
  undo: []
}>()
</script>

<template>
  <div
    class="grid items-center gap-x-3 gap-y-1"
    :class="stacked ? '' : narrow ? 'grid-cols-[1fr_auto]' : 'grid-cols-[5fr_6fr]'"
  >
    <div
      class="flex min-h-8 min-w-0 items-center gap-1"
      :class="changed ? 'font-medium text-fg-strong' : 'text-fg-secondary'"
    >
      <component :is="$props.for ? 'label' : 'span'" :for="$props.for" class="min-w-0">{{
        label
      }}</component>
      <ui-button
        v-if="changed"
        :icon="Undo2"
        variant="ghost"
        small
        :aria-label="$t('chart.panel.undo', { name: label })"
        @click="emit('undo')"
      />
    </div>
    <div class="flex min-w-0 items-center gap-2" :class="stacked ? 'w-full' : 'justify-end'">
      <slot />
    </div>
  </div>
</template>
