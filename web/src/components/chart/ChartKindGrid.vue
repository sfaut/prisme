<!--
  Choice of the kind of a chart in the panel beside it, on Reka UI's
  `RadioGroup`: tiles on three columns, the icon over the name, where the
  preferences have one line (`ChartKindChoice.vue`).
-->
<script setup lang="ts">
import { RadioGroupItem, RadioGroupRoot } from 'reka-ui'

import { type ChartKind, KINDS } from './settings/kinds'

/**
 * Kind chosen.
 */
const model = defineModel<ChartKind>({ required: true })
</script>

<template>
  <radio-group-root v-model="model" class="grid grid-cols-3 gap-1" :aria-label="$t('chart.kinds')">
    <radio-group-item
      v-for="kind in KINDS"
      :key="kind.value"
      :value="kind.value"
      class="flex cursor-pointer flex-col items-center gap-2 rounded-control p-2 text-sm text-fg-secondary hover:bg-surface-sunken hover:text-fg-strong data-[state=checked]:bg-primary/15 data-[state=checked]:font-medium data-[state=checked]:text-fg-strong"
    >
      <component :is="kind.icon" class="size-6 shrink-0" aria-hidden="true" />
      <span class="text-center">{{ kind.label() }}</span>
    </radio-group-item>
  </radio-group-root>
</template>
