<!--
  Modal window, on Reka UI's `Dialog`: the focus stays in the window, the
  page behind no longer scrolls, Escape or a click outside closes it.

  Title and description at the top, closing cross, content (default slot)
  then footer (`footer` slot, for the buttons). `wide` gives a wider window
  of a fixed height, for a window of several sections: its header and its
  footer, buttons at the end, are set apart by a line, and its content goes
  from edge to edge (a list of sections on the full height); `large` makes it
  larger still, for a window of several columns (the library of the
  editors). Escape is told first (`escapeKeyDown`): the window can use it
  for itself, and then keep open. On opening, the focus goes
  to the first input field, or failing that to the first button of the
  footer ("Annuler" of a confirmation); with `focusWindow`, to the window
  itself, for a window whose first field is not where the user starts (the
  filter of a list).
-->
<script setup lang="ts">
import { X } from '@lucide/vue'
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from 'reka-ui'

import UiButton from './UiButton.vue'

const props = defineProps<{
  /**
   * Title of the window.
   */
  title: string
  /**
   * Description, under the title.
   */
  description?: string
  /**
   * Wide window of a fixed height, for a window of several sections: its
   * size stays the same from one section to the next.
   */
  wide?: boolean
  /**
   * Window wider and higher than `wide`, laid out as it, for a window of
   * several columns.
   */
  large?: boolean
  /**
   * On opening, the focus goes to the window itself, not to its first field:
   * Tab then reaches the fields in order.
   */
  focusWindow?: boolean
}>()

const emit = defineEmits<{
  /**
   * Escape is pressed in the window: `preventDefault` keeps it open.
   */
  escapeKeyDown: [event: KeyboardEvent]
}>()

/**
 * Window open or closed.
 */
const open = defineModel<boolean>('open', { required: true })

/**
 * Gives the focus to the first input field of the window, or failing that to
 * the first button of its footer. Without either, Reka UI gives it to the
 * first focusable element (the cross).
 *
 * @param event Reka UI's automatic focus, on opening.
 */
function focusFirst(event: Event): void {
  const content = event.target as HTMLElement
  if (props.focusWindow) {
    event.preventDefault()
    content.focus()
    return
  }
  const target = content.querySelector<HTMLElement>(
    'input:not([disabled]), select, textarea, footer button:not([disabled])',
  )
  if (target !== null) {
    event.preventDefault()
    target.focus()
  }
}
</script>

<template>
  <dialog-root v-model:open="open">
    <dialog-portal>
      <dialog-overlay class="fixed inset-0 z-50 bg-overlay" />
      <dialog-content
        class="fixed top-1/2 left-1/2 z-50 flex w-[calc(100vw-(--spacing(11)))] -translate-1/2 flex-col rounded-overlay border border-line bg-surface text-base shadow-xl"
        :class="
          large
            ? 'h-236 max-h-[calc(100dvh-(--spacing(11)))] max-w-308 overflow-hidden'
            : wide
              ? 'h-207 max-h-[calc(100dvh-(--spacing(11)))] max-w-266 overflow-hidden'
              : 'max-w-149 gap-4 p-4'
        "
        :aria-describedby="description ? undefined : ''"
        @open-auto-focus="focusFirst"
        @escape-key-down="emit('escapeKeyDown', $event)"
      >
        <header
          class="flex gap-3"
          :class="
            wide || large ? 'items-center border-b border-line py-4 ps-6 pe-4' : 'items-start'
          "
        >
          <div class="flex min-w-0 flex-1 flex-col gap-1">
            <dialog-title class="text-lg font-semibold text-fg-strong">{{ title }}</dialog-title>
            <dialog-description v-if="description" class="text-fg-secondary">
              {{ description }}
            </dialog-description>
          </div>
          <dialog-close as-child>
            <ui-button :icon="X" variant="ghost" small :aria-label="$t('ui.close')" />
          </dialog-close>
        </header>
        <slot />
        <footer
          v-if="$slots.footer"
          class="flex gap-3"
          :class="{ 'justify-end border-t border-line px-6 py-4': wide || large }"
        >
          <slot name="footer" />
        </footer>
      </dialog-content>
    </dialog-portal>
  </dialog-root>
</template>
