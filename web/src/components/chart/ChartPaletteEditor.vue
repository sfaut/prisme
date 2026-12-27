<!--
  Making of a palette (`settings/paletteDraft.ts`): a column for each color, in
  the order the series receive them, its lighter shade above and its darker one
  below; the color chosen is changed under them, beside what the palette is
  worth for the eye. A column moves by dragging its number, or with the arrow
  keys on it.
-->
<script setup lang="ts">
import { ArrowLeft, Check, Plus, RotateCcw, Trash2 } from '@lucide/vue'
import { computed, nextTick, ref, useId, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import UiButton from '@/components/ui/UiButton.vue'
import UiColorField from '@/components/ui/UiColorField.vue'
import UiInput from '@/components/ui/UiInput.vue'

import ChartPaletteLegibility from './ChartPaletteLegibility.vue'
import {
  addColor,
  moveColor,
  type PaletteDraft,
  paint,
  recompute,
  removeColor,
  type Shade,
} from './settings/paletteDraft'
import { LONGEST_NAME, MOST_COLORS } from './settings/palettes'

/**
 * Palette being made, changed in place.
 */
const draft = defineModel<PaletteDraft>({ required: true })

const emit = defineEmits<{
  /**
   * Keep the palette.
   */
  keep: []
  /**
   * Go back without it.
   */
  leave: []
}>()

const { t } = useI18n()

/**
 * Id of the name, which its label points to.
 */
const nameId = useId()

/**
 * Shades of a column, from top to bottom.
 */
const SHADES: readonly Shade[] = [1, 0, 2]

/**
 * Name of a shade of a color.
 *
 * @param rank Rank of the color.
 * @param shade Its shade.
 */
function nameOf(rank: number, shade: Shade): string {
  const values = { rank: rank + 1 }
  return [t('ui.color.main', values), t('ui.color.light', values), t('ui.color.dark', values)][
    shade
  ]!
}

/**
 * Color being changed.
 */
const color = computed({
  get: () => draft.value.colors[draft.value.at.rank]![draft.value.at.shade],
  set: (value) => paint(draft.value, value),
})

/**
 * Was a shade of the color set by hand?
 */
const isByHand = computed(() => draft.value.byHand[draft.value.at.rank]!.includes(true))

const numbers = useTemplateRef<HTMLButtonElement[]>('numbers')

/**
 * Moves a color with the arrow keys, the focus following it.
 *
 * @param rank Rank of the color.
 * @param step -1 towards the start, 1 towards the end.
 */
async function shift(rank: number, step: number): Promise<void> {
  moveColor(draft.value, rank, rank + step)
  await nextTick()
  numbers.value?.[draft.value.at.rank]?.focus()
}

/**
 * Rank of the color being dragged, `null` outside a drag.
 */
const dragged = ref<number | null>(null)

/**
 * Starts dragging a color.
 *
 * @param event Start of the drag.
 * @param rank Rank of the color.
 */
function start(event: DragEvent, rank: number): void {
  dragged.value = rank
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', draft.value.colors[rank]![0])
  }
}

/**
 * The color dragged takes the place of the one under the pointer, as it goes.
 *
 * @param event Move of the drag.
 * @param rank Rank of the color under the pointer.
 */
function over(event: DragEvent, rank: number): void {
  if (dragged.value === null) {
    return
  }
  event.preventDefault()
  if (dragged.value !== rank) {
    moveColor(draft.value, dragged.value, rank)
    dragged.value = rank
  }
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex items-center gap-3">
      <ui-button
        :icon="ArrowLeft"
        variant="ghost"
        :aria-label="$t('chart.palette.back')"
        @click="emit('leave')"
      />
      <h3 class="min-w-0 flex-1 text-lg font-semibold text-fg-strong">
        {{ draft.id ? $t('chart.palette.change') : $t('chart.palette.new') }}
      </h3>
      <ui-button
        :label="$t('chart.palette.keep')"
        :icon="Check"
        tone="primary"
        :disabled="draft.name.trim() === ''"
        @click="emit('keep')"
      />
    </div>
    <div class="flex flex-col gap-2">
      <label :for="nameId" class="font-medium text-fg-strong">{{ $t('chart.palette.name') }}</label>
      <ui-input :id="nameId" v-model="draft.name" :maxlength="LONGEST_NAME" class="w-80" />
    </div>
    <div class="flex flex-col gap-3">
      <div
        class="palette grid gap-1"
        :style="{ '--columns': MOST_COLORS }"
        role="group"
        :aria-label="$t('ui.color.palette')"
        @dragend="dragged = null"
      >
        <div
          v-for="(shades, rank) in draft.colors"
          :key="rank"
          class="flex min-w-0 flex-col gap-1"
          :class="{ 'opacity-50': rank === dragged }"
          @dragenter="over($event, rank)"
          @dragover="over($event, rank)"
          @drop.prevent
        >
          <button
            ref="numbers"
            type="button"
            draggable="true"
            class="flex h-6 cursor-grab items-center justify-center rounded-control text-sm tabular-nums hover:bg-surface-sunken hover:text-fg-strong"
            :class="rank === draft.at.rank ? 'font-semibold text-fg-strong' : 'text-fg-secondary'"
            :aria-label="$t('chart.palette.move', { rank: rank + 1 })"
            @click="draft.at = { rank, shade: 0 }"
            @dragstart="start($event, rank)"
            @keydown.left.prevent="shift(rank, -1)"
            @keydown.right.prevent="shift(rank, 1)"
          >
            {{ rank + 1 }}
          </button>
          <button
            v-for="shade in SHADES"
            :key="shade"
            type="button"
            class="shade cursor-pointer rounded-control"
            :class="shade === 0 ? 'h-12' : 'h-8'"
            :style="{ backgroundColor: shades[shade] }"
            :aria-label="nameOf(rank, shade)"
            :aria-pressed="rank === draft.at.rank && shade === draft.at.shade"
            @click="draft.at = { rank, shade }"
          />
        </div>
        <button
          v-if="draft.colors.length < MOST_COLORS"
          type="button"
          class="flex min-w-0 cursor-pointer items-center justify-center rounded-control border border-dashed border-line text-fg-secondary hover:border-primary hover:text-fg-strong"
          :aria-label="$t('chart.palette.add')"
          @click="addColor(draft)"
        >
          <Plus class="size-5" aria-hidden="true" />
        </button>
      </div>
      <p class="text-sm text-fg-secondary">{{ $t('chart.palette.order_help') }}</p>
    </div>
    <div class="flex flex-wrap items-start gap-8">
      <section class="flex w-80 flex-col gap-3" :aria-label="nameOf(draft.at.rank, draft.at.shade)">
        <h4 class="font-semibold text-fg-strong">{{ nameOf(draft.at.rank, draft.at.shade) }}</h4>
        <ui-color-field v-model="color" />
        <div class="flex flex-wrap gap-2">
          <ui-button
            v-if="isByHand"
            :label="$t('chart.palette.shades')"
            :icon="RotateCcw"
            @click="recompute(draft)"
          />
          <ui-button
            v-if="draft.colors.length > 1"
            :label="$t('chart.palette.remove')"
            :icon="Trash2"
            @click="removeColor(draft)"
          />
        </div>
      </section>
      <chart-palette-legibility
        :colors="draft.colors.map(([main]) => main)"
        class="min-w-60 flex-1"
      />
    </div>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

/* As many columns as a palette can have: a color keeps its width when others come. */
.palette {
  grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
}

/* The shade being changed stands out by a ring apart from its color. */
.shade[aria-pressed='true'] {
  outline: var(--focus-width) solid var(--color-fg-strong);
  outline-offset: var(--focus-width);
}
</style>
