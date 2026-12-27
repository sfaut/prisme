<!--
  Choice of the kind of a chart, on Reka UI's `RadioGroup` (arrow keys, one
  stop of Tab): each kind with its icon and its name, on as many lines as
  needed.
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
  <radio-group-root v-model="model" class="flex flex-wrap gap-1" :aria-label="$t('chart.kinds')">
    <radio-group-item
      v-for="kind in KINDS"
      :key="kind.value"
      :value="kind.value"
      class="inline-flex h-7 cursor-pointer items-center gap-2 rounded-control px-2 text-base text-fg-secondary hover:bg-surface-sunken hover:text-fg-strong data-[state=checked]:bg-primary/15 data-[state=checked]:font-medium data-[state=checked]:text-fg-strong"
    >
      <component :is="kind.icon" class="size-4 shrink-0" aria-hidden="true" />
      <span class="text-trim">{{ kind.label() }}</span>
    </radio-group-item>
  </radio-group-root>
</template>
