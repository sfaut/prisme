<!--
  Activity bar of a document's tab: a dark column on its left edge, under the
  documents' tabs, whose buttons (`groups`, given by the kind of the document:
  `EditorActivityBar.vue`, `NotebookActivityBar.vue`) open and close the
  panels of the tab. A closed panel leaves no trace in the tab: its button,
  released, is the way back. A pressed button is lit, with a mark of the
  primary color on the bar's edge. The tooltip, on the right of the button,
  names the panel, then its shortcut, smaller: the state of the button says
  what the click does.
  At the bottom of the bar, a button resets the display of the document, and
  the last one shares the room again.
  Each button has its shortcut, Ctrl-K then a key (`panelChord.ts`), given
  in its tooltip; the bar of the active document alone follows them. Those
  common to the documents (library, saving, closing) are followed by the bar
  of the tabs (`DocumentTabBar.vue`).
-->
<script lang="ts">
/**
 * Button of a panel.
 */
export interface PanelButton {
  /**
   * Name of the panel, its accessible label and its tooltip.
   */
  label: string
  /**
   * Icon of the panel.
   */
  icon: Component
  /**
   * Second key of its shortcut, after Ctrl-K.
   */
  key: string
  /**
   * Is the panel open?
   */
  open: boolean
  /**
   * Opens or closes the panel.
   */
  toggle: () => void
}
</script>

<script setup lang="ts">
import { LayoutDashboard, RotateCcw } from '@lucide/vue'
import { type Component, watchEffect } from 'vue'

import { type Tooltip, vTooltip } from '@/components/ui/tooltip'

import { chordLabel, followChords } from './panelChord'

const props = defineProps<{
  /**
   * Buttons of the bar, in groups set apart by a line.
   */
  groups: PanelButton[][]
  /**
   * Is the document the active one? Its bar follows the shortcuts.
   */
  active: boolean
  /**
   * What the reset brings back to its defaults, in the tooltip of its button.
   */
  resetDescription: string
  /**
   * How the room is shared again, in the tooltip of its button.
   */
  distributeDescription: string
}>()

const emit = defineEmits<{
  /**
   * The user brings the display of the document back to its defaults.
   */
  reset: []
  /**
   * The user shares the room again between the panels.
   */
  distribute: []
}>()

/**
 * Tooltip of a button: the name of its panel, and its shortcut.
 *
 * @param button Button of a panel.
 */
function tooltip(button: PanelButton): Tooltip {
  return { title: button.label, shortcut: chordLabel(button.key) }
}

/**
 * Second key of the shortcut that shares the room.
 */
const DISTRIBUTE_KEY = '='

/**
 * Second key of the shortcut that resets the display.
 */
const RESET_KEY = '0'

/**
 * Runs the action of the second key of a shortcut.
 *
 * @param key Second key, lowercased.
 * @returns Is the key one of the bar's?
 */
function runChord(key: string): boolean {
  if (key === DISTRIBUTE_KEY) {
    emit('distribute')
    return true
  }
  if (key === RESET_KEY) {
    emit('reset')
    return true
  }
  const button = props.groups.flat().find((candidate) => candidate.key === key)
  button?.toggle()
  return button !== undefined
}

// The bar of the active document follows the shortcuts, while it is active.
watchEffect((onCleanup) => {
  if (props.active) {
    onCleanup(followChords(runChord))
  }
})

/**
 * Classes of a button of the bar.
 */
const BUTTON =
  'activity-button relative inline-flex size-8 cursor-pointer items-center justify-center rounded-control text-on-activity hover:text-on-activity-strong aria-pressed:bg-on-activity-strong/10 aria-pressed:text-on-activity-strong'
</script>

<template>
  <nav
    class="flex w-12 shrink-0 flex-col items-center justify-between bg-activity py-2"
    :aria-label="$t('panel.bar.label')"
  >
    <div class="flex flex-col items-center gap-2">
      <template v-for="(group, index) in groups" :key="index">
        <span v-if="index > 0" class="w-5 border-t border-activity-line" aria-hidden="true" />
        <div class="flex flex-col gap-1">
          <button
            v-for="button in group"
            :key="button.label"
            type="button"
            :class="BUTTON"
            :aria-label="button.label"
            :aria-pressed="button.open"
            v-tooltip:right="tooltip(button)"
            @click="button.toggle()"
          >
            <component :is="button.icon" class="size-5" aria-hidden="true" />
          </button>
        </div>
      </template>
    </div>
    <div class="flex flex-col gap-1">
      <button
        type="button"
        :class="BUTTON"
        :aria-label="$t('panel.reset.title')"
        v-tooltip:right="{
          title: $t('panel.reset.title'),
          description: resetDescription,
          shortcut: chordLabel(RESET_KEY),
        }"
        @click="emit('reset')"
      >
        <RotateCcw class="size-5" aria-hidden="true" />
      </button>
      <button
        type="button"
        :class="BUTTON"
        :aria-label="$t('panel.distribute.title')"
        v-tooltip:right="{
          title: $t('panel.distribute.title'),
          description: distributeDescription,
          shortcut: chordLabel(DISTRIBUTE_KEY),
        }"
        @click="emit('distribute')"
      >
        <LayoutDashboard class="size-5" aria-hidden="true" />
      </button>
    </div>
  </nav>
</template>

<style scoped>
@reference "@/assets/main.css";

/* Mark of a pressed button, against the bar's edge, two steps away. */
.activity-button[aria-pressed='true']::before {
  content: '';
  position: absolute;
  inset-inline-start: calc(--spacing(2) * -1);
  inset-block: --spacing(2);
  border-inline-start: var(--marker-width) solid var(--color-primary);
}
</style>
