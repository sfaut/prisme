<!--
  Buttons of the result tab shown, right of the result tabs, side by side
  with the fold button of the results, as in the console's header:

  - Refresh: runs the query again in the tab; during the refresh, or while it
    waits for the running batch, it stops it. A query that only runs again
    from the editor (a write, a setting of the session, a statement that
    runs others) keeps the button, disabled, its tooltip saying why.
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
import { Funnel, RefreshCw, RefreshCwOff, Share } from '@lucide/vue'
import { computed } from 'vue'

import type { RefreshRefusal } from '@/api/generated/RefreshRefusal'
import { type QueryTab } from '@/api/querySession/state'
import { type RefreshState, showsGrid } from '@/api/querySession/selectors'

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
   * Refresh of the tab: running, waiting, possible or not.
   */
  refresh: RefreshState
  /**
   * Choices of the export menu, by destination, given by the view of the
   * tab; absent until that view is mounted.
   */
  exportGroups?: MenuGroup[]
}>()

const emit = defineEmits<{
  /**
   * The user asks to run the query again.
   */
  refresh: []
  /**
   * The user stops the refresh, or cancels it while it waits.
   */
  'stop-refresh': []
  /**
   * The user expands or collapses the form of the user filter.
   */
  'toggle-filter': []
}>()

/**
 * Is a refresh running or waiting? Its button then stops it.
 */
const refreshing = computed(() => props.refresh === 'running' || props.refresh === 'queued')

/**
 * Why a query only runs again from the editor, by the refusal of its refresh.
 */
const REFUSALS: Record<RefreshRefusal, string> = {
  write: 'Cette requête modifie la base : réexécutez-la depuis l’éditeur',
  session: 'Réglage de la session : réexécutez-le depuis l’éditeur',
  block: 'Ce bloc peut donner plusieurs résultats : réexécutez-le depuis l’éditeur',
}

/**
 * Tooltip of the refresh button: what a click does, by the state of the
 * refresh, or why it is disabled.
 */
const refreshTooltip = computed(() => {
  switch (props.refresh) {
    case 'refused':
      return {
        title: 'Rafraîchissement indisponible',
        description: props.tab.refreshRefusal === null ? '' : REFUSALS[props.tab.refreshRefusal],
      }
    case 'running':
      return { title: 'Arrêter le rafraîchissement', description: 'Le résultat actuel est gardé' }
    case 'queued':
      return {
        title: 'Annuler le rafraîchissement',
        description: 'En attente de la fin des requêtes en cours',
      }
    default:
      return { title: 'Rafraîchir', description: 'Relance la requête' }
  }
})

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
    :icon="refreshing ? RefreshCwOff : RefreshCw"
    variant="ghost"
    :tone="refreshing ? 'primary' : 'neutral'"
    small
    :disabled="refresh === 'unavailable' || refresh === 'refused'"
    :aria-label="refreshing ? 'Arrêter le rafraîchissement' : 'Rafraîchir'"
    v-tooltip="refreshTooltip"
    @click="refreshing ? emit('stop-refresh') : emit('refresh')"
  />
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
