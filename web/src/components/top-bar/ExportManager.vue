<!--
  Exports manager, in the top bar: its button, with a progress dot while
  exports run, opens the list of the user's exports (`ExportItem.vue`), the
  most recent first, on Reka UI's `Popover`.

  Its head gives the room the files of the exports take: the exports folder
  is only cleaned from here, by removing exports. Files of Prisme that no
  export references (copied into the folder, internal database replaced)
  are counted apart, with their removal.

  The manager follows the exports from its mounting (`stores/exports.ts`),
  so that the end of an export is announced while the list is closed.
-->
<script setup lang="ts">
import { FileDown } from '@lucide/vue'
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'
import { computed, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'

import type { FolderUsage } from '@/api/generated/FolderUsage'
import { formatBytes, formatNumber } from '@/utils/format'
import { cssPixels } from '@/utils/cssLength'
import { useExportsStore } from '@/stores/exports'

import ExportItem from './ExportItem.vue'
import UiProgressDot from '@/components/ui/UiProgressDot.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { vTooltip } from '@/components/ui/tooltip'

/**
 * Gap with the button, in pixels (`--popup-offset` of the theme).
 *
 * Fixed size: Reka UI's `side-offset` only takes pixels, so this theme
 * length is read once (`docs/guides/DEVELOPER.md`, section "Lengths in
 * pixels").
 */
const OFFSET = cssPixels('--popup-offset', 4)

const store = useExportsStore()
const { t } = useI18n()

onMounted(() => store.start())
onUnmounted(() => store.dispose())

/**
 * Label of the button, with the number of running exports.
 */
const title = computed(() =>
  store.runningCount === 0
    ? t('top-bar.exports.title')
    : t('top-bar.exports.title_running', { count: store.runningCount }),
)

/**
 * Number of files and their size: "4 fichiers · 1,2 Go".
 *
 * @param usage Files and their total size.
 */
function formatUsage(usage: FolderUsage): string {
  const files = t('top-bar.exports.files', { count: formatNumber(usage.count) }, usage.count)
  return `${files} · ${formatBytes(usage.bytes)}`
}
</script>

<template>
  <popover-root>
    <popover-trigger as-child>
      <button
        type="button"
        class="inline-flex h-8 shrink-0 cursor-pointer items-center justify-center gap-2 rounded-control text-fg-secondary hover:text-fg-strong data-[state=open]:text-fg-strong"
        :class="store.runningCount === 0 ? 'w-8' : 'px-2'"
        :aria-label="title"
        v-tooltip="{
          title: $t('top-bar.exports.show'),
          description:
            store.runningCount > 0
              ? $t('top-bar.exports.running', { count: store.runningCount })
              : '',
        }"
      >
        <ui-progress-dot v-if="store.runningCount > 0" progress="loading" />
        <file-down class="size-5 shrink-0" aria-hidden="true" />
      </button>
    </popover-trigger>
    <popover-portal>
      <popover-content
        align="end"
        :side-offset="OFFSET"
        class="z-50 flex max-h-(--reka-popover-content-available-height) w-120 flex-col gap-3 rounded-overlay border border-line bg-surface p-4 text-base shadow-lg"
      >
        <div class="flex items-center justify-between gap-3">
          <h2 class="font-semibold text-fg-strong">{{ $t('top-bar.exports.title') }}</h2>
          <span
            class="text-sm text-fg-secondary"
            v-tooltip="{
              title: $t('top-bar.exports.usage.title'),
              description: $t('top-bar.exports.usage.description'),
            }"
          >
            {{ formatUsage(store.usage) }}
          </span>
        </div>
        <ui-message
          v-if="store.error"
          tone="error"
          :message="store.error"
          @close="store.error = null"
        />
        <div
          v-if="store.orphans.count > 0"
          class="flex items-center justify-between gap-3 text-sm text-fg-secondary"
        >
          <span
            v-tooltip="{
              title: $t('top-bar.exports.orphans.title'),
              description: $t('top-bar.exports.orphans.description'),
            }"
          >
            {{ $t('top-bar.exports.orphans.label', { usage: formatUsage(store.orphans) }) }}
          </span>
          <ui-button
            :label="$t('top-bar.exports.orphans.remove')"
            tone="error"
            small
            v-tooltip="$t('top-bar.exports.orphans.remove_title')"
            @click="store.clearOrphans()"
          />
        </div>
        <ul
          v-if="store.exports.length > 0"
          class="flex min-h-0 flex-col divide-y divide-line overflow-y-auto"
        >
          <export-item v-for="entry in store.exports" :key="entry.id" :entry="entry" />
        </ul>
        <p v-else class="text-fg-secondary">
          {{ $t('top-bar.exports.empty') }}
        </p>
      </popover-content>
    </popover-portal>
  </popover-root>
</template>
