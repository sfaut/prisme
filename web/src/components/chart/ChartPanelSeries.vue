<!--
  Series drawn by a chart: the color of each one, and their order, changed by
  dragging the grip of a line, or with the arrow keys on it. A series keeps its
  color when it moves (`docs/roadmaps/ABSCISSE.md`, decision 27).
-->
<script setup lang="ts">
import type { DrawnSeries } from 'abscisse'
import type { Shades } from 'abscisse/palette'
import { GripVertical } from '@lucide/vue'
import { computed, nextTick, ref, useTemplateRef } from 'vue'

import UiColorPicker from '@/components/ui/UiColorPicker.vue'
import { movedItems } from '@/components/tab/tabDrag'

const props = defineProps<{
  /**
   * Series drawn, in the order of the drawing.
   */
  series: readonly DrawnSeries[]
  /**
   * Colors of the palette in use.
   */
  palette: readonly Shades[]
  /**
   * Can the series be put in another order? Not those of a ranking, nor the
   * nodes of the flows.
   */
  movable: boolean
}>()

const emit = defineEmits<{
  /**
   * New order of the names.
   */
  reorder: [names: string[]]
}>()

/**
 * Color chosen for a series, by its name.
 */
const colors = defineModel<Record<string, string>>('colors', { required: true })

/**
 * Most series listed: beyond, no eye tells their colors apart.
 */
const MOST_LISTED = 50

const listed = computed(() => props.series.slice(0, MOST_LISTED))

const grips = useTemplateRef<HTMLButtonElement[]>('grips')

/**
 * Rank of the series being dragged, `null` outside a drag.
 */
const dragged = ref<number | null>(null)

/**
 * Puts a series in another place.
 *
 * @param from Its rank.
 * @param to Its new rank.
 */
function move(from: number, to: number): void {
  if (to >= 0 && to < listed.value.length) {
    emit(
      'reorder',
      movedItems(
        props.series.map(({ name }) => name),
        from,
        to,
      ),
    )
  }
}

/**
 * Moves a series with the arrow keys, the focus following it.
 *
 * @param rank Its rank.
 * @param step -1 upwards, 1 downwards.
 */
async function shift(rank: number, step: number): Promise<void> {
  move(rank, rank + step)
  await nextTick()
  grips.value?.[Math.min(Math.max(rank + step, 0), listed.value.length - 1)]?.focus()
}

/**
 * Starts dragging a series.
 *
 * @param event Start of the drag.
 * @param rank Its rank.
 */
function start(event: DragEvent, rank: number): void {
  dragged.value = rank
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', listed.value[rank]!.name)
  }
}

/**
 * Puts the series dragged where it is dropped.
 *
 * @param event Drop.
 * @param rank Rank of the line under the pointer.
 */
function drop(event: DragEvent, rank: number): void {
  if (dragged.value !== null) {
    event.preventDefault()
    move(dragged.value, rank)
    dragged.value = null
  }
}

/**
 * Gives a series a color, or that of its rank back.
 *
 * @param name Name of the series.
 * @param color Color, empty for the automatic one.
 */
function paint(name: string, color: string): void {
  const others = { ...colors.value }
  delete others[name]
  colors.value = color === '' ? others : { ...others, [name]: color }
}
</script>

<template>
  <ul class="flex w-full flex-col gap-1">
    <li
      v-for="({ name, label, color }, rank) in listed"
      :key="name"
      class="flex items-center gap-1 rounded-control"
      :class="{ 'opacity-50': dragged === rank }"
      :draggable="movable && listed.length > 1"
      @dragstart="start($event, rank)"
      @dragover="dragged !== null && $event.preventDefault()"
      @drop="drop($event, rank)"
      @dragend="dragged = null"
    >
      <button
        v-if="movable && listed.length > 1"
        ref="grips"
        type="button"
        class="grid size-8 shrink-0 cursor-grab place-items-center rounded-control text-fg-faint hover:text-fg-strong"
        :aria-label="$t('chart.panel.move', { name: label })"
        @keydown.up.prevent="shift(rank, -1)"
        @keydown.down.prevent="shift(rank, 1)"
      >
        <GripVertical class="size-4" aria-hidden="true" />
      </button>
      <span class="min-w-0 flex-1 wrap-anywhere text-fg">{{ label }}</span>
      <ui-color-picker
        :model-value="colors[name] ?? ''"
        :label="$t('chart.panel.color', { name: label })"
        :automatic="color"
        :palette
        class="w-32 shrink-0"
        @update:model-value="paint(name, $event)"
      />
    </li>
    <li v-if="series.length > MOST_LISTED" class="text-fg-secondary">
      {{ $t('chart.message.ranking_more', { count: series.length - MOST_LISTED }) }}
    </li>
  </ul>
</template>
