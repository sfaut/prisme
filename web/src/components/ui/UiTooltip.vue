<!--
  Bubble of the tooltips, a single one for the whole page (mounted by
  `App.vue`): it shows the tooltip that the `v-tooltip` directive gave to
  the element under the pointer, after a short hover, or to the element that
  takes the keyboard focus. A short text in a small font on a dark
  background, above its element, so that the pointer does not hide it;
  under it when there is no room above. On the right of its element for a
  tooltip given on that side (`v-tooltip:right`, `data-tooltip-side`), on
  its left when there is no room on the right, and the other way round for
  `v-tooltip:left`.

  Each part of the tooltip has its own element and its own class, styled
  here only: the title (`.tooltip-title`), then on its line the keyboard
  shortcut (`.tooltip-shortcut`, smaller, subtle); under them, the
  description (`.tooltip-description`, subtle).

  Built on the browser's own tools: the `popover` attribute (`hint`: shows in
  the top layer, over the windows, and closes with Escape) and the anchor
  positioning of CSS, which places it against its element without measuring
  anything in script. Colors from the theme (`--tooltip-*`, `main.css`).
-->
<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

import {
  TOOLTIP_ATTRIBUTE,
  TOOLTIP_DESCRIPTION_ATTRIBUTE,
  TOOLTIP_SHORTCUT_ATTRIBUTE,
  shownTooltip,
  tooltipSideOf,
} from './tooltip'

/**
 * Delay of the hover before the tooltip shows, in milliseconds.
 */
const SHOW_DELAY = 400

/**
 * Anchor name given to the element of the shown tooltip.
 */
const ANCHOR = '--tooltip'

/**
 * Element of the bubble, a popover.
 */
const bubble = useTemplateRef<HTMLElement>('bubble')

/**
 * Timer of the hover delay, `undefined` when none is running.
 */
let timer: ReturnType<typeof setTimeout> | undefined

/**
 * Element with a tooltip that contains the target of an event, if any.
 *
 * @param target Target of the event.
 */
function elementOf(target: EventTarget | null): HTMLElement | null {
  return target instanceof Element ? target.closest<HTMLElement>(`[${TOOLTIP_ATTRIBUTE}]`) : null
}

/**
 * Shows the tooltip of an element after `delay`, or hides the shown one.
 * Passing from a shown tooltip to another element shows the next one at once.
 *
 * @param element Element whose tooltip to show, `null` to hide.
 * @param delay Delay before it shows, in milliseconds.
 */
function schedule(element: HTMLElement | null, delay: number): void {
  clearTimeout(timer)
  if (element === shownTooltip.element) {
    return
  }
  if (element === null) {
    shownTooltip.element = null
    return
  }
  timer = setTimeout(
    () => {
      shownTooltip.title = element.getAttribute(TOOLTIP_ATTRIBUTE) ?? ''
      shownTooltip.description = element.getAttribute(TOOLTIP_DESCRIPTION_ATTRIBUTE) ?? ''
      shownTooltip.shortcut = element.getAttribute(TOOLTIP_SHORTCUT_ATTRIBUTE) ?? ''
      shownTooltip.side = tooltipSideOf(element)
      shownTooltip.element = element
    },
    shownTooltip.element ? 0 : delay,
  )
}

/**
 * The pointer enters an element: its tooltip after the hover delay, or none.
 *
 * @param event Event of the pointer.
 */
function onPointerOver(event: PointerEvent): void {
  schedule(elementOf(event.target), SHOW_DELAY)
}

/**
 * The pointer leaves the page.
 *
 * @param event Event of the pointer.
 */
function onPointerOut(event: PointerEvent): void {
  if (event.relatedTarget === null) {
    schedule(null, 0)
  }
}

/**
 * A press hides the tooltip, until the pointer enters another element.
 */
function onPointerDown(): void {
  clearTimeout(timer)
  shownTooltip.element = null
}

/**
 * The keyboard focus enters an element: its tooltip at once. Not for a text
 * field, where the bubble would cover what is being typed.
 *
 * @param event Event of the focus.
 */
function onFocusIn(event: FocusEvent): void {
  const target = event.target
  if (
    target instanceof HTMLElement &&
    target.matches(':focus-visible') &&
    !target.matches('input, textarea, [contenteditable]')
  ) {
    schedule(elementOf(target), 0)
  }
}

/**
 * The focus leaves the element of the shown tooltip.
 *
 * @param event Event of the focus.
 */
function onFocusOut(event: FocusEvent): void {
  if (shownTooltip.element !== null && elementOf(event.target) === shownTooltip.element) {
    schedule(null, 0)
  }
}

/**
 * The bubble closes by itself (Escape, another popover): the state follows.
 *
 * @param event Toggle event of the popover.
 */
function onToggle(event: ToggleEvent): void {
  // The event comes after the fact: the bubble may be open again, for another element.
  if (event.newState === 'closed' && !bubble.value?.matches(':popover-open')) {
    shownTooltip.element = null
  }
}

// The bubble follows the shown element: anchored to it, open while there is one.
watch(
  () => shownTooltip.element,
  (element, previous) => {
    previous?.style.removeProperty('anchor-name')
    if (bubble.value === null) {
      return
    }
    if (element === null) {
      if (bubble.value.matches(':popover-open')) {
        bubble.value.hidePopover()
      }
      return
    }
    // Reopened for each element: an open bubble keeps the position it fell
    // back to for the previous element (under it, near the top of the
    // window), even where the next one leaves room above.
    if (bubble.value.matches(':popover-open')) {
      bubble.value.hidePopover()
    }
    element.style.setProperty('anchor-name', ANCHOR)
    bubble.value.showPopover()
  },
  { flush: 'post' },
)

/**
 * Events listened to on the whole document, by type.
 */
const LISTENERS = {
  pointerover: onPointerOver,
  pointerout: onPointerOut,
  pointerdown: onPointerDown,
  focusin: onFocusIn,
  focusout: onFocusOut,
} as const

onMounted(() => {
  for (const [type, listener] of Object.entries(LISTENERS)) {
    document.addEventListener(type, listener as EventListener, true)
  }
})

onBeforeUnmount(() => {
  clearTimeout(timer)
  for (const [type, listener] of Object.entries(LISTENERS)) {
    document.removeEventListener(type, listener as EventListener, true)
  }
})
</script>

<template>
  <div
    ref="bubble"
    popover="hint"
    role="tooltip"
    class="ui-tooltip"
    :data-side="shownTooltip.side"
    @toggle="onToggle"
  >
    <span class="tooltip-head">
      <span class="tooltip-title">{{ shownTooltip.title }}</span>
      <kbd v-if="shownTooltip.shortcut" class="tooltip-shortcut">{{ shownTooltip.shortcut }}</kbd>
    </span>
    <span v-if="shownTooltip.description" class="tooltip-description">
      {{ shownTooltip.description }}
    </span>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

/* Above its element, centered on it: the pointer, which covers the bottom of
   the element, does not hide the text. Near an edge of the window, it lines up
   with the element's side instead; under it when there is no room above. The
   gap stands on both sides, whichever side the bubble falls back to. */
.ui-tooltip {
  position-anchor: --tooltip;
  inset: auto;
  position-area: top;
  position-try-fallbacks:
    top span-right,
    top span-left,
    flip-block,
    bottom span-right,
    bottom span-left;
  margin: 0;
  margin-block: var(--popup-offset);
  max-inline-size: --spacing(96);
  padding: --spacing(1) --spacing(3);
  overflow: hidden;
  border: none;
  border-radius: var(--radius-control);
  background: var(--tooltip-bg);
  color: var(--tooltip-fg);
  font-size: var(--text-sm);
  line-height: 1.4;
  overflow-wrap: anywhere;
  /* The pointer passes through: the bubble never hides what it explains. */
  pointer-events: none;

  &:popover-open {
    display: flex;
    flex-direction: column;
  }

  /* The title, then its shortcut on the same line, at its end. */
  .tooltip-head {
    display: flex;
    gap: --spacing(2);
    align-items: baseline;
    justify-content: space-between;
  }

  /* A long value (a cell) shows its first lines only, with its line breaks. */
  .tooltip-title {
    display: -webkit-box;
    min-width: 0;
    white-space: pre-line;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 12;
    line-clamp: 12;
    overflow: hidden;
  }

  .tooltip-shortcut {
    flex-shrink: 0;
    color: var(--tooltip-fg-subtle);
    font-family: var(--font-sans);
    font-size: var(--text-xs);
    white-space: nowrap;
  }

  /* A description of several parts gives each its line. */
  .tooltip-description {
    color: var(--tooltip-fg-subtle);
    white-space: pre-line;
  }

  /* Beside its element, centered on it; on the other side when there is no
     room on this one. */
  &[data-side='right'],
  &[data-side='left'] {
    position-area: right;
    position-try-fallbacks: flip-inline;
    margin-block: 0;
    margin-inline: var(--popup-offset);
  }

  &[data-side='left'] {
    position-area: left;
  }
}
</style>
