<!--
  Columns of a chart that takes several, the figures or the levels of a pie: a
  list for each, a button that removes it, and one that adds the next column.
-->
<script setup lang="ts">
import { Plus, X } from '@lucide/vue'
import { computed } from 'vue'

import UiButton from '@/components/ui/UiButton.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

const props = defineProps<{
  /**
   * Columns offered.
   */
  items: { label: string; value: string }[]
  /**
   * What the columns are, read by screen readers.
   */
  label: string
  /**
   * Text of the button that adds one.
   */
  add: string
  /**
   * Fewest columns, whose buttons to remove are left out.
   */
  least: number
  /**
   * Most columns.
   */
  most: number
}>()

/**
 * Columns chosen, in their order.
 */
const model = defineModel<string[]>({ required: true })

/**
 * Columns not chosen yet.
 */
const free = computed(() => props.items.filter(({ value }) => !model.value.includes(value)))

/**
 * Columns that a list offers: its own, and those not chosen elsewhere.
 *
 * @param own Column of the list.
 */
function offered(own: string): { label: string; value: string }[] {
  return props.items.filter(({ value }) => value === own || !model.value.includes(value))
}
</script>

<template>
  <div class="flex min-w-0 flex-1 flex-col gap-1" role="group" :aria-label="label">
    <div v-for="(field, rank) in model" :key="field" class="flex items-center gap-1">
      <ui-select
        :model-value="field"
        :items="offered(field)"
        :label="`${label} ${rank + 1}`"
        class="min-w-0 flex-1"
        @update:model-value="model = model.with(rank, $event!)"
      />
      <ui-button
        v-if="model.length > least"
        :icon="X"
        variant="ghost"
        :aria-label="$t('chart.panel.remove', { name: field })"
        @click="model = model.toSpliced(rank, 1)"
      />
    </div>
    <span v-if="free.length > 0 && model.length < most" class="flex">
      <ui-button
        :label="add"
        :icon="Plus"
        variant="ghost"
        small
        @click="model = [...model, free[0]!.value]"
      />
    </span>
  </div>
</template>
