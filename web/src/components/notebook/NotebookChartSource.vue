<!--
  Cell whose result a chart draws, in the header of the chart: the SQL cells of
  the notebook, by their names. Folded, the chart only tells it, at the place it
  has in the list.
-->
<script setup lang="ts">
import { computed } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import UiSelect from '@/components/ui/UiSelect.vue'

import { isSameName } from './cellName'

const props = defineProps<{
  /**
   * Cells of the notebook.
   */
  cells: NotebookCell[]
  /**
   * Is the chart folded?
   */
  folded: boolean
}>()

/**
 * Name of the cell drawn, empty as long as none is chosen.
 */
const name = defineModel<string>({ required: true })

/**
 * Names offered, that of a cell no longer there included: the chart tells what
 * it lacks.
 */
const names = computed(() => {
  const all = props.cells.filter(({ kind }) => kind === 'sql').map((cell) => cell.name)
  return name.value === '' || all.some((one) => isSameName(one, name.value))
    ? all
    : [...all, name.value]
})

/**
 * Name chosen, as its cell writes it; absent as long as there is none.
 */
const chosen = computed(() => names.value.find((one) => isSameName(one, name.value)))
</script>

<template>
  <span
    v-if="folded"
    class="flex min-w-0 items-center border border-transparent px-3"
    :class="chosen ? 'text-fg-strong' : 'text-fg-faint'"
  >
    <span class="text-trim">{{ chosen ?? $t('notebook.chart.choose') }}</span>
  </span>
  <ui-select
    v-else
    :model-value="chosen"
    :items="names.map((value) => ({ value, label: value }))"
    :label="$t('notebook.chart.source')"
    :placeholder="$t('notebook.chart.choose')"
    class="min-w-0"
    @update:model-value="(value) => (name = value ?? '')"
  />
</template>
