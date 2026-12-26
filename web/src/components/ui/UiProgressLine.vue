<!--
  Bar of the progress of a work, on an edge of what follows it: the bottom of
  a tab (`DocumentTab.vue`), the top of the content of a cell
  (`NotebookCellFrame.vue`), which places it. It is as thick as a stroke.

  The bar grows by a transform (`scaleX`), which the compositor of the browser
  animates alone: a transition of its width, started again by each batch of
  rows, made the page compute its layout and paint at every frame of a
  reception. Measured on 2026-10-31 for 1 million rows: received in 17 to
  20 s with the transform, 22 to 23 s with the width
  (`docs/reference/PERFORMANCES.md`, chapter 12).
-->
<script setup lang="ts">
withDefaults(
  defineProps<{
    /**
     * Completed share of the work, from 0 to 1, `null` when unknown: a segment
     * then goes back and forth.
     */
    fraction: number | null
    /**
     * Color of the bar, by role.
     */
    tone?: 'primary' | 'success' | 'warning' | 'error'
    /**
     * What the bar follows, read by screen readers; absent when the element
     * around it says it already.
     */
    label?: string
  }>(),
  { tone: 'primary', label: undefined },
)
</script>

<template>
  <span
    class="progress-line"
    :role="label ? 'progressbar' : undefined"
    :aria-label="label"
    :aria-valuenow="label && fraction !== null ? Math.round(fraction * 100) : undefined"
    :aria-hidden="label ? undefined : true"
  >
    <span
      class="progress-line-bar"
      :class="[tone, { indeterminate: fraction === null }]"
      :style="fraction === null ? undefined : { transform: `scaleX(${fraction})` }"
    />
  </span>
</template>

<style scoped>
/* The segment of an unknown share stays within the line. */
.progress-line {
  display: block;
  block-size: var(--progress-line-height);
  overflow: hidden;
}

.progress-line-bar {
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

/* The segment takes 30 % of the line: shifted by 70 / 30 of its width, it
   touches the right edge. */
@keyframes sweep {
  from {
    transform: translateX(0);
  }

  to {
    transform: translateX(calc(70% / 0.3));
  }
}
</style>
