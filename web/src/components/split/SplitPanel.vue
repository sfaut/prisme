<!--
  Panel of a splitter of Prisme (`splitLayout.ts`). Its
  size is a CSS length: its default size (a theme variable), or the size kept
  for it, in CSS pixels, as its line left it (`v-model:size`); folded, it
  takes its folded size exactly (`v-model:folded`, owned by the parent). The
  panel that fills (`fill`) takes the room left by the others. A panel
  without a default size, nor a size kept, shares that room with it in equal
  parts: the line that next moves it, or the panel beside, keeps its size
  first (`isShared`). The browser shares the room alone: a panel has no
  smallest size for it, so that the panels always fit in their group, and a
  window too small shrinks the panel that fills first, then the others, which
  find their size again once it grows. The smallest size (`minSize`) is only
  the threshold of a drag: below it, the line folds the panel, or stops.
  A panel that holds it (`holdMinSize`) keeps it open in the browser too:
  a window too small then makes the panel around its group scroll.
  A content that does not fit in its panel scrolls in it: nothing is
  clipped, nor goes over the panels beside.
  A change of size that does not come from a drag animates quickly (folding,
  unfolding, the panel that fills taking or giving the room, a key on a
  line), with Tailwind's default duration and curve: the three parts of
  `flex` interpolate, a growth going from 1 to 0 included, and the smallest
  size held, which comes back with the unfolding. During the drag
  of a line (`data-resizing` on the group), the panel follows the pointer
  without delay, except while a panel of the group folds or unfolds
  (`data-folding` on the panel and on the group, from the change to the end
  of its transition): all the panels of the group then animate, as for a
  button, and the line glides to its place. With
  reduced motion asked, it changes size at once. Its content shows or hides
  at once.
-->
<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import { type SplitPanelEntry, useSplitGroup } from './splitLayout'

const props = defineProps<{
  /**
   * Id of the panel, named by the line that resizes it.
   */
  id: string
  /**
   * Does the panel fill the room left by the others?
   */
  fill?: boolean
  /**
   * Default size, a CSS length of the theme (`var(--side-panel-width)`).
   */
  defaultSize?: string
  /**
   * Smallest size a drag gives the panel open: below it, the line folds the
   * panel, or stops. The browser does not hold to it.
   */
  minSize?: string
  /**
   * Does the browser hold the open panel to its smallest size? Without it,
   * the panel shrinks with the window down to nothing.
   */
  holdMinSize?: boolean
  /**
   * Folded size; the panel folds only with one.
   */
  foldedSize?: string
}>()

/**
 * Size kept, in CSS pixels; `null`: the default size.
 */
const size = defineModel<number | null>('size', { default: null })

/**
 * Is the panel folded?
 */
const folded = defineModel<boolean>('folded', { default: false })

const group = useSplitGroup('SplitPanel')

const element = useTemplateRef<HTMLElement>('element')

/**
 * Size shown during a drag, in CSS pixels.
 */
const shown = ref<number | null>(null)

/**
 * Size of the panel along the group. Without a smallest size (`0`) unless
 * the open panel holds it (`holdMinSize`): its content never keeps it from
 * shrinking (`docs/guides/DEVELOPER.md`, section "Splitters").
 */
const style = computed(() => {
  const property = group.direction() === 'vertical' ? 'minBlockSize' : 'minInlineSize'
  if (folded.value && props.foldedSize !== undefined) {
    return { flex: `0 0 ${props.foldedSize}`, [property]: '0' }
  }
  const min = { [property]: (props.holdMinSize && props.minSize) || '0' }
  if (props.fill) {
    return { flex: '1 1 0', ...min }
  }
  const pixels = shown.value ?? size.value
  if (pixels === null && props.defaultSize === undefined) {
    return { flex: '1 1 0', ...min }
  }
  const basis = pixels === null ? props.defaultSize : `${pixels}px`
  return { flex: `0 1 ${basis}`, ...min }
})

/**
 * Is the panel folding or unfolding, until the end of its transition? The
 * whole group then animates, during the drag of a line too.
 */
const folding = ref(false)

watch(
  () => folded.value && props.foldedSize !== undefined,
  () => {
    // Without motion, no transition would end to clear the mark.
    folding.value = !window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
  },
)

/**
 * Ends the folding or unfolding once a transition of the panel itself ends.
 * A fold always changes the growth or the shrink of `flex`: a transition
 * always runs, and ends or is cancelled.
 *
 * @param event End or cancel of a transition, maybe of a descendant.
 */
function onTransitionDone(event: TransitionEvent): void {
  if (event.target === event.currentTarget) {
    folding.value = false
  }
}

watch(folding, (value) => group.folding(entry, value))

const entry: SplitPanelEntry = {
  id: () => props.id,
  element: () => element.value,
  isFill: () => props.fill === true,
  isFolded: () => folded.value && props.foldedSize !== undefined,
  isShared: () =>
    !props.fill &&
    !(folded.value && props.foldedSize !== undefined) &&
    size.value === null &&
    props.defaultSize === undefined,
  minSize: () => props.minSize,
  foldedSize: () => props.foldedSize,
  showSize: (pixels) => {
    shown.value = pixels
  },
  keepSize: (pixels) => {
    shown.value = null
    size.value = pixels
  },
  fold: (value) => {
    folded.value = value
  },
}

onMounted(() => group.register(entry))
onBeforeUnmount(() => {
  group.folding(entry, false)
  group.unregister(entry)
})
</script>

<template>
  <div
    :id="id"
    ref="element"
    class="split-panel"
    :style="style"
    :data-folding="folding || undefined"
    @transitionend="onTransitionDone"
    @transitioncancel="onTransitionDone"
  >
    <slot />
  </div>
</template>

<style scoped>
.split-panel {
  overflow: auto;
  /* The smallest size too: held open (`holdMinSize`), it comes back with the
     unfolding, which it would otherwise make jump. */
  transition-property: flex-grow, flex-shrink, flex-basis, min-block-size, min-inline-size;
  transition-duration: var(--default-transition-duration);
  transition-timing-function: var(--default-transition-timing-function);
}

/* A drag animates the panels only while one of them folds or unfolds. */
[data-resizing]:not([data-folding]) > .split-panel {
  transition: none;
}

@media (prefers-reduced-motion: reduce) {
  .split-panel {
    transition: none;
  }
}
</style>
