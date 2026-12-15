<!--
  Message in a colored banner: information, success, warning or error, each
  with its icon. The message shows in its parts (`UiMessage`): the
  sentences of Prisme, then a text quoted from elsewhere, as it was written.

  Every banner can be closed: the cross on the right hides it and emits
  `close`, for the parent that holds the message to forget it. A new message
  shows the banner again. The default slot holds actions on the right of the
  message ("Reconnecter" button...). A small banner (`small`) takes the text
  of the descriptions.
-->
<script setup lang="ts">
import { CircleAlert, CircleCheckBig, CircleX, Info, X } from '@lucide/vue'
import { ref, watch } from 'vue'

import UiButton from './UiButton.vue'
import UiMessage from './UiMessage.vue'

const props = defineProps<{
  /**
   * Tone of the banner.
   */
  tone: 'info' | 'success' | 'warning' | 'error'
  /**
   * Message.
   */
  title: string
  /**
   * Small size: the text of the descriptions, for a banner inside a list of
   * settings.
   */
  small?: boolean
}>()

const emit = defineEmits<{
  /**
   * The user closes the banner.
   */
  close: []
}>()

/**
 * Classes and icon of each tone, the classes written out so that Tailwind finds them.
 */
const TONES = {
  info: { classes: 'bg-primary/15 text-primary', icon: Info },
  success: { classes: 'bg-success/12 text-success', icon: CircleCheckBig },
  warning: { classes: 'bg-warning/12 text-warning', icon: CircleAlert },
  error: { classes: 'bg-error/12 text-error', icon: CircleX },
} as const

/**
 * Banner closed by the user, until its message changes.
 */
const closed = ref(false)

watch(
  () => props.title,
  () => (closed.value = false),
)

/**
 * Hides the banner and tells the parent.
 */
function close(): void {
  closed.value = true
  emit('close')
}
</script>

<template>
  <div
    v-if="!closed"
    role="alert"
    class="flex items-start gap-3 rounded-control px-3 py-3"
    :class="[TONES[tone].classes, small ? 'text-sm' : 'text-base']"
  >
    <component :is="TONES[tone].icon" class="size-5 shrink-0" aria-hidden="true" />
    <ui-message :text="title" class="flex-1" />
    <slot />
    <ui-button
      :icon="X"
      variant="ghost"
      small
      aria-label="Fermer"
      class="text-current"
      @click="close"
    />
  </div>
</template>
