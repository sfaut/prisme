<!--
  Three displays of a cell, SQL or text (`docs/roadmaps/NOTEBOOK.md`,
  decisions 17 and 38): its text alone, both, its result or its rendering
  alone. Three buttons in the same place for every kind of cell, the one of
  the current display lit.
-->
<script setup lang="ts">
import { Code, Columns2, Eye, Rows2, Table } from '@lucide/vue'
import { type Component, computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { CellView } from '@/api/generated/CellView'

const props = defineProps<{
  /**
   * Is the cell a SQL one? Its result is under its text.
   */
  sql: boolean
}>()

/**
 * Display of the cell.
 */
const view = defineModel<CellView>({ required: true })

const { t } = useI18n()

/**
 * Buttons, in their order on screen.
 */
const buttons = computed<{ value: CellView; label: string; icon: Component }[]>(() =>
  props.sql
    ? [
        { value: 'code', label: t('notebook.view.sql'), icon: Code },
        { value: 'both', label: t('notebook.view.sql_result'), icon: Rows2 },
        { value: 'result', label: t('notebook.view.result'), icon: Table },
      ]
    : [
        { value: 'code', label: t('notebook.view.code'), icon: Code },
        { value: 'both', label: t('notebook.view.code_preview'), icon: Columns2 },
        { value: 'result', label: t('notebook.view.rendering'), icon: Eye },
      ],
)
</script>

<template>
  <span class="flex items-center" role="group" :aria-label="$t('notebook.view.label')">
    <button
      v-for="button in buttons"
      :key="button.value"
      type="button"
      class="inline-flex size-8 cursor-pointer items-center justify-center rounded-control text-fg-faint hover:text-fg-strong aria-pressed:bg-surface-raised aria-pressed:text-fg-strong"
      :aria-pressed="view === button.value"
      :aria-label="button.label"
      @click="view = button.value"
    >
      <component :is="button.icon" class="size-5" aria-hidden="true" />
    </button>
  </span>
</template>
