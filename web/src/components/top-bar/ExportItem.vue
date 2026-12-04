<!--
  An export in the exports manager (`ExportManager.vue`).

  - Its name, the query in its tooltip, and badges, explained by their
    tooltips: its state ("en cours", with a progress dot, then "prêt",
    "échoué", "arrêté" or "interrompu"), and "fichier manquant" when its
    file left the folder.
  - Its connection, its rows (with the completed share while it runs, when
    the total is known in advance), the size of its file, its duration and
    its throughput. While it runs, the numbers follow its progress and the
    duration runs (shared clock, `clock.ts`). An interrupted export gives
    the rows of its partial file, and ends with its last write.
  - Warnings: more rows than Excel opens, the cause of a failure.
  - Actions: stop a running export, download the file of an ended one,
    partial unless ready (unless empty or missing), remove any of them with
    its file.
-->
<script setup lang="ts">
import { CircleStop, Download, Trash2 } from '@lucide/vue'
import { computed } from 'vue'

import type { ExportInfo } from '@/api/generated/ExportInfo'
import type { ExportState } from '@/api/generated/ExportState'
import { describe } from '@/api/messages'
import { formatBytes, formatDuration, formatRowCount } from '@/api/querySession'
import { EXCEL_MAX_ROWS, useExportsStore } from '@/stores/exports'

import { useClock } from '@/utils/clock'
import { mostAdvanced, percentOf, shareOf } from '@/utils/progress'
import UiProgressDot from '@/components/ui/UiProgressDot.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiStatusBar from '@/components/ui/UiStatusBar.vue'
import { type Tooltip, vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * The export shown.
   */
  entry: ExportInfo
}>()

const store = useExportsStore()
const clock = useClock()

/**
 * Badge of the export.
 */
interface Badge {
  /**
   * Text of the badge.
   */
  label: string
  /**
   * Classes of its colors: a tinted background, its text in the full color.
   */
  tone: string
  /**
   * Its tooltip: what the badge means.
   */
  tooltip: Tooltip
}

/**
 * Badge of each state.
 */
const STATES = {
  running: {
    label: 'en cours',
    tone: 'bg-primary/14 text-primary',
    tooltip: { title: 'Écriture du fichier en cours' },
  },
  ready: {
    label: 'prêt',
    tone: 'bg-success/14 text-success',
    tooltip: { title: 'Fichier complet' },
  },
  failed: {
    label: 'échoué',
    tone: 'bg-error/14 text-error',
    tooltip: { title: 'Fichier partiel', description: 'L’export a échoué' },
  },
  cancelled: {
    label: 'arrêté',
    tone: 'bg-fg-secondary/14 text-fg-secondary',
    tooltip: { title: 'Fichier partiel', description: 'L’export a été arrêté' },
  },
  interrupted: {
    label: 'interrompu',
    tone: 'bg-warning/14 text-warning',
    tooltip: { title: 'Fichier partiel', description: 'Prisme s’est arrêté pendant l’export' },
  },
} as const satisfies Record<ExportState, Badge>

/**
 * Badge of a file gone from the folder.
 */
const MISSING: Badge = {
  label: 'fichier manquant',
  tone: 'bg-error/14 text-error',
  tooltip: { title: 'Fichier manquant', description: 'Supprimé ou déplacé hors de Prisme' },
}

/**
 * Badges of the export: its state, then its file if missing.
 */
const badges = computed<Badge[]>(() => [
  STATES[props.entry.state],
  ...(props.entry.file_missing ? [MISSING] : []),
])

/**
 * Duration of the export, in milliseconds: until now while it runs.
 */
const duration = computed(() => {
  const start = Date.parse(props.entry.created_at)
  if (props.entry.ended_at !== null) {
    return Date.parse(props.entry.ended_at) - start
  }
  // Read so that the duration runs.
  void clock.value
  return Date.now() - start
})

/**
 * Throughput of the writing, in bytes per second; `null` before it has lasted.
 */
const rate = computed(() =>
  duration.value > 0 ? (props.entry.bytes * 1000) / duration.value : null,
)

/**
 * Completed share of a running export, in percent: the most advanced of the
 * share told by the engine and of the rows written out of those expected;
 * `null` when neither is known.
 */
const percent = computed(() => {
  const { state, rows, expected_rows, engine_progress } = props.entry
  const share =
    state === 'running'
      ? mostAdvanced(shareOf(rows, expected_rows), engine_progress?.fraction ?? null)
      : null
  return share === null ? null : percentOf(share)
})

/**
 * Rows written, with the completed share if known.
 */
const rows = computed(() => {
  const count = formatRowCount(props.entry.rows, null)
  return percent.value === null ? count : `${count} (${percent.value} %)`
})
</script>

<template>
  <li class="flex flex-col gap-2 py-3">
    <div class="flex items-center gap-2">
      <span class="min-w-0 flex-1 truncate font-medium text-fg-strong" v-tooltip="entry.sql">
        {{ entry.name }}
      </span>
      <span
        v-for="badge in badges"
        :key="badge.label"
        class="inline-flex shrink-0 items-center gap-1 rounded-full px-2 text-sm font-medium whitespace-nowrap"
        :class="badge.tone"
        v-tooltip="badge.tooltip"
      >
        <ui-progress-dot v-if="badge === STATES.running" progress="loading" />
        <span class="text-trim-lower">{{ badge.label }}</span>
      </span>
      <ui-button
        v-if="entry.state === 'running'"
        :icon="CircleStop"
        variant="ghost"
        small
        aria-label="Arrêter l’export"
        v-tooltip="{ title: 'Arrêter l’export', description: 'Le fichier partiel reste' }"
        @click="store.cancel(entry.id)"
      />
      <ui-button
        v-if="entry.state !== 'running'"
        :icon="Download"
        variant="ghost"
        small
        :disabled="entry.file_missing || entry.bytes === 0"
        aria-label="Télécharger"
        v-tooltip="entry.state === 'ready' ? 'Télécharger' : 'Télécharger le fichier partiel'"
        @click="store.download(entry.id)"
      />
      <ui-button
        :icon="Trash2"
        variant="ghost"
        tone="error"
        small
        aria-label="Retirer"
        v-tooltip="
          entry.state === 'running'
            ? { title: 'Retirer l’export', description: 'Arrête l’export et supprime le fichier' }
            : { title: 'Retirer l’export', description: 'Supprime le fichier' }
        "
        @click="store.remove(entry.id)"
      />
    </div>
    <ui-status-bar>
      <span>{{ entry.connection_name }}</span>
      <span>{{ rows }}</span>
      <span>{{ formatBytes(entry.bytes) }}</span>
      <span>{{ formatDuration(duration) }}</span>
      <span v-if="rate !== null">{{ formatBytes(rate) }}/s</span>
    </ui-status-bar>
    <p v-if="entry.rows > EXCEL_MAX_ROWS" class="text-sm text-warning">
      Excel n’en ouvre que les {{ EXCEL_MAX_ROWS.toLocaleString('fr-FR') }} premières lignes.
    </p>
    <ui-message v-if="entry.error" :text="describe(entry.error)" class="text-sm text-error" />
  </li>
</template>
