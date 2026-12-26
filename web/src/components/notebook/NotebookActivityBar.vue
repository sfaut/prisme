<!--
  Activity bar of a notebook's tab (`PanelActivityBar.vue`): the list of its
  cells, then the data explorer of its grids. The reset brings back its panels and its width; the sharing gives
  the side panels their default size.
-->
<script setup lang="ts">
import { Braces, Workflow } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import PanelActivityBar, { type PanelButton } from '@/components/panel/PanelActivityBar.vue'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'
import { useSettingsStore } from '@/stores/settings'

const props = defineProps<{
  /**
   * Notebook of the tab.
   */
  notebook: NotebookEntry
  /**
   * Is the notebook the active document? Its bar follows the shortcuts.
   */
  active: boolean
}>()

const { t } = useI18n()
const notebooks = useNotebooksStore()
const settings = useSettingsStore()

/**
 * Display of the notebook.
 */
const display = computed(() => notebooks.displayOf(props.notebook))

/**
 * Buttons of the bar.
 */
const groups = computed<PanelButton[][]>(() => [
  [
    {
      label: t('panel.panel.cells'),
      icon: Workflow,
      key: 'n',
      open: display.value.cells.open,
      toggle: () =>
        notebooks.changeDisplay(props.notebook, {
          cells: { ...display.value.cells, open: !display.value.cells.open },
        }),
    },
  ],
  [
    {
      label: t('panel.panel.explorer'),
      icon: Braces,
      key: 'x',
      open: display.value.explorer.open,
      toggle: () =>
        notebooks.changeDisplay(props.notebook, {
          explorer: { ...display.value.explorer, open: !display.value.explorer.open },
        }),
    },
  ],
])

/**
 * Brings back the panels and the width of the notebook to their defaults.
 */
function reset(): void {
  notebooks.changeDisplay(props.notebook, {
    width_percent: settings.notebook.widthPercent,
    cells: { open: true, size: null },
    explorer: { open: false, size: null },
  })
}

/**
 * Gives the side panels their default size.
 */
function distribute(): void {
  notebooks.changeDisplay(props.notebook, {
    cells: { ...display.value.cells, size: null },
    explorer: { ...display.value.explorer, size: null },
  })
}
</script>

<template>
  <panel-activity-bar
    :groups="groups"
    :active="active"
    :reset-description="$t('notebook.reset')"
    :distribute-description="$t('notebook.distribute')"
    @reset="reset"
    @distribute="distribute"
  />
</template>
