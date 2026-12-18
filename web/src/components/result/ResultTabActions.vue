<!--
  Buttons of the result tab shown, right of the result tabs, side by side
  with the fold button of the results, as in the console's header:

  - User filter, when the tab shows a grid: a funnel, as in the console,
    expands or collapses the filter's form. Collapsed, the filter stays
    applied; the button shows it in the primary color.
  - Export, when the tab shows a grid: its menu, given by the view of the
    tab (`ResultView.vue`), groups its choices by destination. In a file,
    the selection or the displayed result as CSV or as a CTE, or the full
    result; in the clipboard or in the editor, as a CTE, or the selection as
    an `IN` clause.
-->
<script setup lang="ts">
import { Funnel, Share } from '@lucide/vue'
import { computed } from 'vue'

import { type QueryTab } from '@/api/querySession/state'
import { showsGrid } from '@/api/querySession/selectors'

import type { MenuGroup } from '@/components/ui/menuItem'
import UiButton from '@/components/ui/UiButton.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import { vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Tab shown.
   */
  tab: QueryTab
  /**
   * Choices of the export menu, by destination, given by the view of the
   * tab; absent until that view is mounted.
   */
  exportGroups?: MenuGroup[]
}>()

const emit = defineEmits<{
  /**
   * The user expands or collapses the form of the user filter.
   */
  'toggle-filter': []
}>()

/**
 * Label of the user filter button: what a click does, and whether the
 * filter keeps only some rows.
 */
const filterLabel = computed(
  () =>
    `${props.tab.filterOpen ? 'Masquer le filtre' : 'Filtrer'}${props.tab.filter.text === '' ? '' : ' (filtre actif)'}`,
)
</script>

<template>
  <ui-button
    v-if="showsGrid(tab)"
    :icon="Funnel"
    variant="ghost"
    :tone="tab.filter.text === '' ? 'neutral' : 'primary'"
    small
    :class="{ 'bg-surface-raised': tab.filterOpen }"
    :aria-pressed="tab.filterOpen"
    :aria-label="filterLabel"
    v-tooltip="{
      title: tab.filterOpen ? 'Masquer le filtre' : 'Filtrer',
      description: tab.filter.text === '' ? '' : 'Filtre actif',
    }"
    @click="emit('toggle-filter')"
  />
  <ui-dropdown-menu v-if="showsGrid(tab) && exportGroups" :groups="exportGroups">
    <ui-button :icon="Share" variant="ghost" small aria-label="Exporter" v-tooltip="'Exporter'" />
  </ui-dropdown-menu>
</template>
