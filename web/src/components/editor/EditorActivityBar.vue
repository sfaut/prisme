<!--
  Activity bar of an editor's tab (`PanelActivityBar.vue`): first the object
  navigator; then the panels of the view, from top to bottom (editor,
  results, Pivoteur); then the data explorer and the console. The reset
  covers its panels, its navigator, the grids and the sections of the
  Pivoteur of its result tabs (`editorDisplays.reset`); the sharing gives
  equal heights to the open panels of the view, their default size to the
  side panels and the console.

  The panels are those of the display of the editor (`editorDisplays`
  store), kept even while it has no connection.
-->
<script setup lang="ts">
import { Braces, Code, ListTree, SquareTerminal, Table, TableProperties } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Panels } from '@/api/generated/Panels'

import { useEditorDisplaysStore } from '@/stores/editorDisplays'
import { useEditorsStore } from '@/stores/editors'
import PanelActivityBar, { type PanelButton } from '@/components/panel/PanelActivityBar.vue'

const props = defineProps<{
  /**
   * Id of the editor of the tab.
   */
  editorId: number
  /**
   * Is the editor the active one? Its bar follows the shortcuts.
   */
  active: boolean
}>()

const { t } = useI18n()
const displays = useEditorDisplaysStore()
const editors = useEditorsStore()

/**
 * Buttons of the bar, in groups set apart by a line.
 */
const groups = computed<PanelButton[][]>(() => {
  const panels = displays.displayOf(props.editorId).panels
  const toggle = (name: keyof Panels) => () => (panels[name].open = !panels[name].open)
  return [
    [
      {
        label: t('panel.panel.navigator'),
        icon: ListTree,
        key: 'n',
        open: panels.navigator.open,
        toggle: toggle('navigator'),
      },
    ],
    [
      {
        label: t('panel.panel.editor'),
        icon: Code,
        key: 'e',
        open: panels.editor.open,
        toggle: toggle('editor'),
      },
      {
        label: t('panel.panel.result'),
        icon: Table,
        key: 'r',
        open: panels.results.open,
        toggle: toggle('results'),
      },
      {
        label: t('panel.panel.pivot'),
        icon: TableProperties,
        key: 'p',
        open: panels.pivot.open,
        toggle: toggle('pivot'),
      },
    ],
    [
      {
        label: t('panel.panel.explorer'),
        icon: Braces,
        key: 'x',
        open: panels.explorer.open,
        toggle: toggle('explorer'),
      },
      {
        label: t('panel.panel.console'),
        icon: SquareTerminal,
        key: 'c',
        open: panels.console.open,
        toggle: toggle('console'),
      },
    ],
  ]
})

/**
 * Shares the room again: the results and the Pivoteur share the height
 * with the panel that fills, in equal parts (a height `null`), and the side
 * panels and the console take their default size.
 */
function distribute(): void {
  const panels = displays.displayOf(props.editorId).panels
  for (const name of ['results', 'pivot', 'console', 'navigator', 'explorer'] as const) {
    panels[name].size = null
  }
}

/**
 * Brings the display of the editor back to the defaults.
 */
function reset(): void {
  const editor = editors.editors.find((candidate) => candidate.id === props.editorId)
  displays.reset(props.editorId, editor?.connectionId ?? null)
}
</script>

<template>
  <panel-activity-bar
    :groups="groups"
    :active="active"
    :reset-description="$t('panel.reset.description')"
    :distribute-description="$t('panel.distribute.description')"
    @reset="reset"
    @distribute="distribute"
  />
</template>
