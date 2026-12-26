<!--
  Tab of a document bar: that of the documents (`DocumentTabBar.vue`) and the result
  bar of each editor (`EditorView.vue`). Both bars look and behave the same:

  - Look: a pill (`tab-pill` in `main.css`, shared with the tabs of the
    console): the active tab is filled (`surface-raised`), its text darker;
    a line sets two inactive tabs apart. The bottom edge of a tab stays free
    for the progress bar of the result tabs.
  - Height: that of a button, its small buttons inside.
  - Focus: no outline. The tabs activate as they get the focus (arrow keys),
    so the focused tab is the active, filled one.
  - Progress, when the tab follows a work (`progress`: the query of a
    result tab, the last batch of an editor): a dot before the label,
    which pulses while the work runs and stays once it has ended, and a bar
    on the bottom edge of the tab: indeterminate (a segment that goes back
    and forth) when the completed share is unknown (`fraction`), green once
    the work has ended, orange once stopped by the user, red on failure,
    none while it waits for its turn or before any work (`idle`: a grey,
    still dot, which keeps the place of the dot in the tab).
    The bar grows by a transform, which the compositor of the browser
    animates alone: a transition of its width, started again by each batch
    of rows, made the page compute its layout and paint at every frame of a
    reception. Measured on 2026-10-31 for 1 million rows: received in 17 to
    20 s with the transform, 22 to 23 s with the width
    (`docs/reference/PERFORMANCES.md`, chapter 12).
  - Content: the dot, what the bar puts in the default slot (label), then
    the tab's buttons side by side: those of the `actions` slot, then the
    cross. The buttons show on hovering the tab or on the active tab.
  - Cross (or middle click): emits `close`.
  - Dragging the tab moves it (`tabDrag.ts`), with an insertion marker as for
    the grid's columns.

  To place in the Reka UI `TabsList` of the bar.
-->
<script setup lang="ts">
import { X } from '@lucide/vue'
import { TabsTrigger } from 'reka-ui'
import { computed } from 'vue'

import type { TabProgress } from '@/api/querySession/selectors'

import type { TabDrag } from './tabDrag'
import UiButton from '@/components/ui/UiButton.vue'
import UiProgressDot from '@/components/ui/UiProgressDot.vue'
import { type Tooltip, vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Value of the tab in its `TabsRoot`.
   */
  value: number
  /**
   * Position of the tab in its bar.
   */
  index: number
  /**
   * Number of tabs in the bar: the marker after the last one.
   */
  count: number
  /**
   * Dragging of the bar's tabs.
   */
  drag: TabDrag
  /**
   * Accessible label of the cross.
   */
  closeLabel: string
  /**
   * Tooltip of the cross.
   */
  closeTooltip: string | Tooltip
  /**
   * Progress of the work the tab follows; absent, neither dot nor bar.
   */
  progress?: TabProgress
  /**
   * Completed share of the work, from 0 to 1, `null` or absent when
   * unknown.
   */
  fraction?: number | null
}>()

const emit = defineEmits<{
  /**
   * The user closes the tab.
   */
  close: []
}>()

/**
 * Color of the bar, by progress: that of the action while the work runs.
 */
const TONES = {
  idle: null,
  waiting: null,
  executing: 'primary',
  loading: 'primary',
  done: 'success',
  stopped: 'warning',
  error: 'error',
} as const satisfies Record<TabProgress, string | null>

/**
 * Color of the bar: none without progress, nor before any work, nor while
 * the work waits for its turn.
 */
const barTone = computed(() => (props.progress === undefined ? null : TONES[props.progress]))

/**
 * Completed share shown by the bar, `null` when unknown.
 */
const shownFraction = computed(() => props.fraction ?? null)
</script>

<template>
  <tabs-trigger
    :value="value"
    as="div"
    class="group tab-pill h-8 max-w-107 min-w-0 shrink-0 gap-3 ps-3 pe-1 text-base"
    :class="{
      'drop-before': drag.dropAt.value === index,
      'drop-after': drag.dropAt.value === count && index === count - 1,
    }"
    @pointerdown="drag.onDown($event, index)"
    @pointermove="drag.onMove"
    @pointerup="drag.onDrop"
    @pointercancel="drag.onDrop"
    @auxclick.middle.prevent="emit('close')"
  >
    <ui-progress-dot v-if="progress" :progress="progress" />
    <slot />
    <span v-if="barTone" class="tab-progress" aria-hidden="true">
      <span
        class="tab-progress-bar"
        :class="[barTone, { indeterminate: shownFraction === null }]"
        :style="shownFraction === null ? undefined : { transform: `scaleX(${shownFraction})` }"
      />
    </span>
    <!-- The buttons side by side, without the gap that sets the label apart. -->
    <span class="flex items-center">
      <slot name="actions" />
      <ui-button
        :icon="X"
        variant="ghost"
        small
        :aria-label="closeLabel"
        v-tooltip="closeTooltip"
        class="invisible group-hover:visible group-data-[state=active]:visible"
        @mousedown.stop
        @click.stop="emit('close')"
      />
    </span>
  </tabs-trigger>
</template>

<style scoped>
/* Insertion marker of a moved tab, as for the grid's columns. */
.drop-before {
  box-shadow: inset var(--marker-width) 0 0 var(--color-primary);
}

.drop-after {
  box-shadow: inset calc(-1 * var(--marker-width)) 0 0 var(--color-primary);
}

/* Progress bar, along the tab's bottom edge, between its rounded corners. */
.tab-progress {
  position: absolute;
  inset-inline: var(--radius-tab);
  inset-block-end: 0;
  block-size: var(--tab-progress-height);
  overflow: hidden;
}

/* The completed share scales the bar from its left edge (`scaleX`). A
   transition of its width would make the page draw at every frame of a
   reception (see the comment at the top). */
.tab-progress-bar {
  display: block;
  block-size: 100%;
  transform-origin: left;
  transition: transform 0.3s ease-out;

  &.primary {
    background: var(--color-primary);
  }

  &.success {
    background: var(--color-success);
  }

  &.warning {
    background: var(--color-warning);
  }

  &.error {
    background: var(--color-error);
  }

  /* Unknown share: a segment goes back and forth from one edge to the other. */
  &.indeterminate {
    inline-size: 30%;
    animation: sweep 1.2s ease-in-out infinite alternate;
  }
}

/* The segment takes 30 % of the tab: shifted by 70 / 30 of its width,
   it touches the right edge. */
@keyframes sweep {
  from {
    transform: translateX(0);
  }

  to {
    transform: translateX(calc(70% / 0.3));
  }
}
</style>
