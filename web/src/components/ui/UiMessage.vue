<!--
  Message for the user (`messages.ts`): the text of Prisme, then, when
  another program explains it (a server, an engine, a driver, the system,
  the SQL parser), the sentence that names its author and its answer as it
  was written, preformatted: monospace, its spaces and line breaks kept, so
  that the carets of an engine (`^`) stay under the word they point at; a
  line too long for the width scrolls rather than wrapping. Every engine
  thus shows its answers the same way.

  Without a tone, the message takes the color and the size of its
  container (notification, list). With a tone (information, success,
  warning, error), it shows in a colored banner with its icon (`tones.ts`),
  which the cross on the right hides and emits `close`, for the parent that
  holds the message to forget it; a new message shows the banner again. The
  default slot holds actions on the right of the message ("Reconnecter"
  button...). A small banner (`small`) takes the text of the descriptions.
-->
<script setup lang="ts">
import { X } from '@lucide/vue'
import { computed, ref, watch } from 'vue'

import { type Message, plain } from '@/api/messages'
import UiButton from './UiButton.vue'
import { TONES, type Tone } from './tones'

const props = defineProps<{
  /**
   * Message, or text of Prisme alone.
   */
  message: Message | string
  /**
   * Tone of the banner; absent, the message without a banner.
   */
  tone?: Tone
  /**
   * Small banner: the text of the descriptions, for a banner inside a list
   * of settings.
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
 * Message shown.
 */
const said = computed(() =>
  typeof props.message === 'string' ? plain(props.message) : props.message,
)

/**
 * Banner closed by the user, until its message changes.
 */
const closed = ref(false)

watch(said, () => (closed.value = false))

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
    :role="tone === undefined ? undefined : 'alert'"
    class="flex min-w-0 items-start gap-3"
    :class="
      tone === undefined
        ? []
        : ['rounded-control px-3 py-3', TONES[tone].banner, small ? 'text-sm' : 'text-base']
    "
  >
    <component
      :is="TONES[tone].icon"
      v-if="tone !== undefined"
      class="size-5 shrink-0"
      aria-hidden="true"
    />
    <div class="flex min-w-0 flex-1 flex-col gap-2">
      <p v-if="said.text !== ''" class="wrap-break-word whitespace-pre-line">{{ said.text }}</p>
      <figure v-if="said.answer" class="flex min-w-0 flex-col gap-1">
        <figcaption class="text-sm font-medium wrap-break-word">
          {{ $t('ui.answer', { author: said.answer.author }) }}
        </figcaption>
        <!-- v-text: no space of the template around the text, which keeps its own. -->
        <pre
          class="overflow-x-auto border-s border-current/30 ps-3 font-mono text-sm"
          v-text="said.answer.text"
        />
      </figure>
    </div>
    <slot />
    <ui-button
      v-if="tone !== undefined"
      :icon="X"
      variant="ghost"
      small
      :aria-label="$t('ui.close')"
      class="text-current"
      @click="close"
    />
  </div>
</template>
