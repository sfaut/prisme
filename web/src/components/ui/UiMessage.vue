<!--
  Message of Prisme (`messages.ts`), shown in its parts (`messageParts`):
  the sentences of Prisme, as text; then, when the message quotes another
  program (a server, an engine, a driver, the system, the SQL parser), the
  sentence that names its author, as a caption, and its text as it was
  written: monospace, its spaces and line breaks kept, so that the carets of
  an engine (`^^^`) stay under the word they point at, behind a line of the
  color of the text. Every engine thus shows its answers the same way.

  It takes the color and the size of its container (banner, toast, list).
-->
<script setup lang="ts">
import { computed } from 'vue'

import { messageParts } from '@/api/messages'

const props = defineProps<{
  /**
   * Message, as `messages.ts` writes it.
   */
  text: string
}>()

/**
 * Parts of the message.
 */
const parts = computed(() => messageParts(props.text))
</script>

<template>
  <div class="flex min-w-0 flex-col gap-2">
    <p v-if="parts.lead !== ''" class="wrap-break-word whitespace-pre-line">{{ parts.lead }}</p>
    <figure v-if="parts.quote" class="flex min-w-0 flex-col gap-1">
      <figcaption class="text-sm font-medium wrap-break-word">
        {{ parts.quote.author }} :
      </figcaption>
      <!-- v-text: no space of the template around the text, which keeps its own. -->
      <blockquote
        class="border-s border-current/30 ps-3 font-mono text-sm wrap-break-word whitespace-pre-wrap"
        v-text="parts.quote.text"
      />
    </figure>
  </div>
</template>
