<!--
  State of the synchronisation with the internal database, in the top bar:
  every change (editors, connections, settings, profile) is saved there, and
  read back from it. An icon per state, explained by its tooltip: nothing
  exchanged yet, reading, changes waiting for the delay of their save,
  writing (a save running), refused write (its cause under the text),
  everything synchronised.
-->
<script setup lang="ts">
import {
  Database,
  DatabaseArrowDown,
  DatabaseArrowUp,
  DatabaseBackup,
  DatabaseCheck,
  DatabaseX,
} from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { syncFailure, syncState } from '@/api/sync'
import { type Tooltip, vTooltip } from '@/components/ui/tooltip'
import { flatText } from '@/api/messages'

const { t } = useI18n()

/**
 * Text, icon and tone of each state.
 */
const STATES = {
  idle: { text: () => t('top-bar.sync.idle'), icon: Database, tone: 'text-fg-secondary' },
  reading: {
    text: () => t('top-bar.sync.reading'),
    icon: DatabaseArrowDown,
    tone: 'text-fg-secondary',
  },
  pending: {
    text: () => t('top-bar.sync.pending'),
    icon: DatabaseBackup,
    tone: 'text-fg-secondary',
  },
  writing: {
    text: () => t('top-bar.sync.writing'),
    icon: DatabaseArrowUp,
    tone: 'text-fg-secondary',
  },
  failed: {
    text: () => t('top-bar.sync.failed'),
    icon: DatabaseX,
    tone: 'text-error',
  },
  synced: {
    text: () => t('top-bar.sync.synced'),
    icon: DatabaseCheck,
    tone: 'text-fg-secondary',
  },
} as const

/**
 * Text, icon and tone of the current state.
 */
const current = computed(() => STATES[syncState.value])

/**
 * Tooltip of the state: its text, and the cause of a refused write.
 */
const tooltip = computed<Tooltip>(() =>
  syncState.value === 'failed' && syncFailure.value !== null
    ? { title: current.value.text(), description: flatText(syncFailure.value) }
    : { title: current.value.text() },
)
</script>

<template>
  <span
    v-tooltip="tooltip"
    role="status"
    :aria-label="current.text()"
    class="inline-flex"
    :class="current.tone"
  >
    <component :is="current.icon" class="size-5 shrink-0" aria-hidden="true" />
  </span>
</template>
