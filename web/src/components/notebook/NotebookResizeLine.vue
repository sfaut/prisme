<!--
  Line that sets the height of a part of a cell, over its whole width: under
  its SQL, or, for its grid, on the bottom border of the cell (`docs/roadmaps/NOTEBOOK.md`, decisions 36 and 37):
  drawn as the lines of the splitters (`split/splitLine.css`), with their
  grip and their band on hover. The pointer grabs it a few steps around the
  line, and the height follows it. The arrows move it by a `rem`. A double
  click, or Enter, gives back the automatic height (`null`).
-->
<script setup lang="ts">
import { ref } from 'vue'

import { rootFontPixels } from '@/utils/cssLength'

const props = defineProps<{
  /**
   * What the line sets, read by screen readers.
   */
  label: string
  /**
   * Element whose height it sets, `null` before it is drawn.
   */
  target: HTMLElement | null
  /**
   * Smallest height, in CSS pixels.
   */
  min: number
  /**
   * Is it on a border already drawn? It draws no line of its own.
   */
  onBorder?: boolean
}>()

const emit = defineEmits<{
  /**
   * The user gives a height, in CSS pixels, or gives back the automatic
   * one (`null`).
   */
  resize: [height: number | null]
}>()

/**
 * Drag under way: height at its start, and ordinate of the pointer then.
 */
let start: { height: number; y: number } | null = null

/**
 * Is a drag under way? The line keeps its band.
 */
const dragging = ref(false)

/**
 * Height shown, in CSS pixels.
 */
function height(): number {
  return props.target?.getBoundingClientRect().height ?? props.min
}

/**
 * Gives a height, held to the smallest one.
 *
 * @param value Height, in CSS pixels.
 */
function give(value: number): void {
  emit('resize', Math.round(Math.max(props.min, value)))
}

/**
 * Press on the line: start of a drag, the pointer captured.
 *
 * @param event Press.
 */
function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0) {
    return
  }
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  start = { height: height(), y: event.clientY }
}

/**
 * Follows the pointer during a drag.
 *
 * @param event Move of the pointer.
 */
function onPointerMove(event: PointerEvent): void {
  if (start !== null && (dragging.value || event.clientY !== start.y)) {
    dragging.value = true
    give(start.height + event.clientY - start.y)
  }
}

/**
 * End of a drag.
 */
function onPointerEnd(): void {
  start = null
  dragging.value = false
}

/**
 * Moves the line from the keyboard.
 *
 * @param event Key pressed.
 */
function onKeyDown(event: KeyboardEvent): void {
  if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
    event.preventDefault()
    give(height() + (event.key === 'ArrowDown' ? 1 : -1) * rootFontPixels())
  } else if (event.key === 'Enter') {
    event.preventDefault()
    emit('resize', null)
  }
}
</script>

<template>
  <div
    class="split-handle"
    role="separator"
    tabindex="0"
    aria-orientation="horizontal"
    data-orientation="vertical"
    :aria-label="label"
    :data-line="onBorder ? 'none' : undefined"
    :data-dragging="dragging || undefined"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerEnd"
    @pointercancel="onPointerEnd"
    @dblclick="emit('resize', null)"
    @keydown="onKeyDown"
  >
    <span class="split-hit" aria-hidden="true" />
  </div>
</template>

<style src="@/components/split/splitLine.css"></style>
