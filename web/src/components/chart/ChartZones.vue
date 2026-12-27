<!--
  Zones of a gauge: the value where each one ends, its name and its color. A
  zone starts where the one before it ends, and is drawn once its end is typed.
-->
<script setup lang="ts">
import type { Shades } from 'abscisse/palette'
import { Plus, X } from '@lucide/vue'
import { computed } from 'vue'

import UiButton from '@/components/ui/UiButton.vue'
import UiColorPicker from '@/components/ui/UiColorPicker.vue'
import UiInput from '@/components/ui/UiInput.vue'

import { readNumber } from './numbers'
import { readZone, writeZone, type Zone } from './settings/zones'

const props = defineProps<{
  /**
   * Colors of the palette in use.
   */
  palette: readonly Shades[]
}>()

/**
 * Zones, as they are saved.
 */
const model = defineModel<string[]>({ required: true })

const zones = computed(() => model.value.map((text) => readZone(text)!))

/**
 * Most zones, more than a dial can show.
 */
const MOST = 12

/**
 * Longest name of a zone, in characters.
 */
const LONGEST_NAME = 100

/**
 * Changes a zone.
 *
 * @param rank Its rank.
 * @param change What changes.
 */
function change(rank: number, change: Partial<Zone>): void {
  model.value = model.value.with(rank, writeZone({ ...zones.value[rank]!, ...change }))
}

/**
 * Takes the end of a zone once it reads as a number, or none once it is empty.
 *
 * @param rank Its rank.
 * @param text Text typed.
 */
function end(rank: number, text: string): void {
  const number = readNumber(text)
  if (text.trim() === '' || number !== null) {
    change(rank, { to: String(number ?? '') })
  }
}

/**
 * Color of the palette for a zone.
 *
 * @param rank Its rank.
 */
const proposed = (rank: number) => props.palette[rank % props.palette.length]![0]

/**
 * Adds a zone.
 */
function add(): void {
  const color = proposed(model.value.length)
  model.value = [...model.value, writeZone({ to: '', color, label: '' })]
}
</script>

<template>
  <div class="flex w-full flex-col gap-3">
    <fieldset
      v-for="(zone, rank) in zones"
      :key="rank"
      class="grid grid-cols-2 gap-1"
      :aria-label="$t('chart.zone.rank', { rank: rank + 1 })"
    >
      <ui-input
        :model-value="zone.to"
        inputmode="decimal"
        :placeholder="$t('chart.zone.to')"
        :aria-label="$t('chart.zone.to')"
        @update:model-value="end(rank, String($event))"
      />
      <ui-input
        :model-value="zone.label"
        :placeholder="$t('chart.zone.name')"
        :aria-label="$t('chart.zone.name')"
        :maxlength="LONGEST_NAME"
        @update:model-value="change(rank, { label: String($event) })"
      />
      <ui-color-picker
        :model-value="zone.color"
        :label="$t('chart.zone.color')"
        :automatic="proposed(rank)"
        :palette
        class="min-w-0"
        @update:model-value="change(rank, { color: $event || proposed(rank) })"
      />
      <ui-button
        :icon="X"
        variant="ghost"
        class="justify-self-start"
        :aria-label="$t('chart.zone.remove', { rank: rank + 1 })"
        @click="model = model.toSpliced(rank, 1)"
      />
    </fieldset>
    <span v-if="model.length < MOST" class="flex">
      <ui-button :label="$t('chart.zone.add')" :icon="Plus" variant="ghost" small @click="add" />
    </span>
  </div>
</template>
