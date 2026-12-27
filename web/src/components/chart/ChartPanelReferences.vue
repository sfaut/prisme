<!--
  Fixed lines of a chart: as many as wanted, each with its axis, its value, its
  name and its color. A line is drawn once its value is typed.
-->
<script setup lang="ts">
import type { Shades } from 'abscisse/palette'
import { Plus, X } from '@lucide/vue'

import type { ChartReference } from '@/api/generated/ChartReference'
import UiButton from '@/components/ui/UiButton.vue'
import UiColorPicker from '@/components/ui/UiColorPicker.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

defineProps<{
  /**
   * Colors of the palette in use.
   */
  palette: readonly Shades[]
}>()

/**
 * Lines, in the order they were added.
 */
const model = defineModel<ChartReference[]>({ required: true })

/**
 * Most lines that a chart keeps.
 */
const MOST = 100

/**
 * Changes a line.
 *
 * @param rank Its rank.
 * @param change What changes.
 */
function change(rank: number, change: Partial<ChartReference>): void {
  model.value = model.value.with(rank, { ...model.value[rank]!, ...change })
}
</script>

<template>
  <div class="flex w-full flex-col gap-3">
    <fieldset
      v-for="(line, rank) in model"
      :key="rank"
      class="grid grid-cols-2 gap-1"
      :aria-label="$t('chart.reference.rank', { rank: rank + 1 })"
    >
      <ui-input
        :model-value="line.label"
        :placeholder="$t('chart.reference.name')"
        :aria-label="$t('chart.reference.name')"
        maxlength="100"
        @update:model-value="change(rank, { label: String($event) })"
      />
      <ui-input
        :model-value="line.at"
        :placeholder="$t('chart.reference.value')"
        :aria-label="$t('chart.reference.value')"
        maxlength="100"
        @update:model-value="change(rank, { at: String($event) })"
      />
      <ui-select
        :model-value="line.axis"
        :items="[
          { value: 'y', label: $t('chart.reference.on_y') },
          { value: 'x', label: $t('chart.reference.on_x') },
        ]"
        :label="$t('chart.reference.axis')"
        @update:model-value="change(rank, { axis: $event as 'x' | 'y' })"
      />
      <div class="flex gap-1">
        <ui-color-picker
          :model-value="line.color"
          :label="$t('chart.reference.color')"
          automatic="var(--color-fg)"
          :palette
          class="min-w-0 flex-1"
          @update:model-value="change(rank, { color: $event })"
        />
        <ui-button
          :icon="X"
          variant="ghost"
          :aria-label="$t('chart.panel.remove', { name: line.label || line.at })"
          @click="model = model.toSpliced(rank, 1)"
        />
      </div>
    </fieldset>
    <span v-if="model.length < MOST" class="flex">
      <ui-button
        :label="$t('chart.reference.add')"
        :icon="Plus"
        variant="ghost"
        small
        @click="model = [...model, { axis: 'y', at: '', label: '', color: '' }]"
      />
    </span>
  </div>
</template>
