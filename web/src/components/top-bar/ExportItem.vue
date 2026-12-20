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
import { useI18n } from 'vue-i18n'

import type { ExportInfo } from '@/api/generated/ExportInfo'
import type { ExportState } from '@/api/generated/ExportState'
import { describe } from '@/api/messages'
import { formatRowCount } from '@/api/querySession/labels'
import { formatBytes, formatDuration, formatNumber } from '@/utils/format'
import { EXCEL_MAX_ROWS, useExportsStore } from '@/stores/exports'

import { useClock } from '@/utils/clock'
import { mostAdvanced, percentOf, shareOf } from '@/utils/progress'
import UiBadge, { type BadgeTone } from '@/components/ui/UiBadge.vue'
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
const { t } = useI18n()
const clock = useClock()

/**
 * Badge of the export.
 */
interface Badge {
  /**
   * State it stands for, or `missing` for a file gone.
   */
  key: ExportState | 'missing'
  /**
   * Text of the badge.
   */
  label: string
  /**
   * Its colors.
   */
  tone: BadgeTone
  /**
   * Its tooltip: what the badge means.
   */
  tooltip: Tooltip
}

/**
 * Badge of each state.
 */
const STATES: Record<ExportState, () => Badge> = {
  running: () => ({
    key: 'running',
    label: t('top-bar.exports.state.running'),
    tone: 'primary',
    tooltip: { title: t('top-bar.exports.state.running_tip') },
  }),
  ready: () => ({
    key: 'ready',
    label: t('top-bar.exports.state.ready'),
    tone: 'success',
    tooltip: { title: t('top-bar.exports.state.ready_tip') },
  }),
  failed: () => ({
    key: 'failed',
    label: t('top-bar.exports.state.failed'),
    tone: 'error',
    tooltip: {
      title: t('top-bar.exports.state.partial'),
      description: t('top-bar.exports.state.failed_tip'),
    },
  }),
  cancelled: () => ({
    key: 'cancelled',
    label: t('top-bar.exports.state.cancelled'),
    tone: 'neutral',
    tooltip: {
      title: t('top-bar.exports.state.partial'),
      description: t('top-bar.exports.state.cancelled_tip'),
    },
  }),
  interrupted: () => ({
    key: 'interrupted',
    label: t('top-bar.exports.state.interrupted'),
    tone: 'warning',
    tooltip: {
      title: t('top-bar.exports.state.partial'),
      description: t('top-bar.exports.state.interrupted_tip'),
    },
  }),
}

/**
 * Badge of a file gone from the folder.
 */
const missing = (): Badge => ({
  key: 'missing',
  label: t('top-bar.exports.state.missing'),
  tone: 'error',
  tooltip: {
    title: t('top-bar.exports.state.missing_tip'),
    description: t('top-bar.exports.state.missing_description'),
  },
})

/**
 * Badges of the export: its state, then its file if missing.
 */
const badges = computed<Badge[]>(() => [
  STATES[props.entry.state](),
  ...(props.entry.file_missing ? [missing()] : []),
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
      <span
        class="min-w-0 flex-1 truncate font-medium text-fg-strong text-trim"
        v-tooltip="entry.sql"
      >
        {{ entry.name }}
      </span>
      <ui-badge
        v-for="badge in badges"
        :key="badge.key"
        :tone="badge.tone"
        class="text-sm"
        v-tooltip="badge.tooltip"
      >
        <template v-if="badge.key === 'running'" #icon>
          <ui-progress-dot progress="loading" />
        </template>
        {{ badge.label }}
      </ui-badge>
      <ui-button
        v-if="entry.state === 'running'"
        :icon="CircleStop"
        variant="ghost"
        small
        :aria-label="$t('top-bar.exports.stop')"
        v-tooltip="{
          title: $t('top-bar.exports.stop'),
          description: $t('top-bar.exports.stop_description'),
        }"
        @click="store.cancel(entry.id)"
      />
      <ui-button
        v-if="entry.state !== 'running'"
        :icon="Download"
        variant="ghost"
        small
        :disabled="entry.file_missing || entry.bytes === 0"
        :aria-label="$t('top-bar.exports.download')"
        v-tooltip="
          entry.state === 'ready'
            ? $t('top-bar.exports.download')
            : $t('top-bar.exports.download_partial')
        "
        @click="store.download(entry.id)"
      />
      <ui-button
        :icon="Trash2"
        variant="ghost"
        tone="error"
        small
        :aria-label="$t('top-bar.exports.remove')"
        v-tooltip="
          entry.state === 'running'
            ? {
                title: $t('top-bar.exports.remove_title'),
                description: $t('top-bar.exports.remove_running'),
              }
            : {
                title: $t('top-bar.exports.remove_title'),
                description: $t('top-bar.exports.remove_ended'),
              }
        "
        @click="store.remove(entry.id)"
      />
    </div>
    <ui-status-bar>
      <span>{{ entry.connection_name }}</span>
      <span>{{ rows }}</span>
      <span>{{ formatBytes(entry.bytes) }}</span>
      <span>{{ formatDuration(duration) }}</span>
      <span v-if="rate !== null">{{
        $t('top-bar.exports.rate', { size: formatBytes(rate) })
      }}</span>
    </ui-status-bar>
    <p v-if="entry.rows > EXCEL_MAX_ROWS" class="text-sm text-warning">
      {{ $t('top-bar.exports.excel', { rows: formatNumber(EXCEL_MAX_ROWS) }) }}
    </p>
    <ui-message v-if="entry.error" :message="describe(entry.error)" tone="error" small />
  </li>
</template>
