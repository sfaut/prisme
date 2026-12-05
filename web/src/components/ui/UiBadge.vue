<!--
  Badge: a pill beside a text, which tells a state or a kind (flavor of a
  source, protocol of a database, state of an export, open transaction).
  Its text is trimmed to its x-height (`text-trim-lower`), the text beside
  it to its capitals (`text-trim`): the pill then stands level with the
  capitals of its neighbour, whatever the size of either. Its font size is
  the caller's (`text-xs` beside a name). Its colors come from `tone`, or,
  without it, from the classes of the caller (`ConnectionFlavorBadge`).
  `large` gives it the height of a button (`h-8`), for a bar of buttons.
-->
<script setup lang="ts">
/**
 * Colors of a badge: a tinted background, its text in the full color.
 */
export type BadgeTone = 'neutral' | 'primary' | 'info' | 'success' | 'warning' | 'error'

defineProps<{
  /**
   * Colors of the badge; absent, those of the caller's classes.
   */
  tone?: BadgeTone
  /**
   * Height of a button, for a bar of buttons.
   */
  large?: boolean
}>()

/**
 * Classes of each tone, written whole, so that Tailwind generates them.
 */
const TONES: Record<BadgeTone, string> = {
  neutral: 'bg-fg-secondary/15 text-fg-secondary',
  primary: 'bg-primary/15 text-primary',
  info: 'bg-info/15 text-info',
  success: 'bg-success/15 text-success',
  warning: 'bg-warning/15 text-warning',
  error: 'bg-error/15 text-error',
}
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center gap-1 rounded-full font-medium whitespace-nowrap"
    :class="[large ? 'h-8 px-4' : 'px-2 py-1', tone ? TONES[tone] : null]"
  >
    <slot name="icon" />
    <span class="text-trim-lower"><slot /></span>
  </span>
</template>
