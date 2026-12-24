<!--
  Pill of the top bar that tells a newer version of Prisme is published: on
  the same baseline as the version, after it ("v0.21.0 disponible"). It
  follows the installation (download with its share, "prête", "Installation…",
  failure) and opens the popover of the update (`UpdatePopover`) on Reka UI's
  `Popover`. It is not there when no version is published, or when the user
  ignores the one that is.

  The state is that of the store (`stores/update.ts`): the pill only shows it.
-->
<script setup lang="ts">
import { CircleArrowUp, LoaderCircle, TriangleAlert } from '@lucide/vue'
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { formatPercent } from '@/utils/format'
import { cssPixels } from '@/utils/cssLength'
import { useUpdateStore } from '@/stores/update'

import UpdatePopover from './UpdatePopover.vue'

/**
 * Gap with the pill, in pixels (`--popup-offset` of the theme): Reka UI's `side-offset` only takes
 * pixels (`docs/guides/DEVELOPER.md`, section "Lengths in pixels").
 */
const OFFSET = cssPixels('--popup-offset', 4)

const update = useUpdateStore()
const { t } = useI18n()

/**
 * Version offered, with its number alone (`0.21.0`).
 */
const version = computed(() => update.available?.version ?? '')

/**
 * Text of the pill, for the phase of the installation.
 */
const label = computed(() => {
  switch (update.phase) {
    case 'downloading':
      return t('update.pill.downloading', { percent: formatPercent(update.progress) })
    case 'ready':
      return t('update.pill.ready', { version: version.value })
    case 'installing':
    case 'restarting':
      return t('update.pill.installing')
    case 'failed':
      return t('update.pill.failed')
    default:
      return t('update.pill.available', { version: version.value })
  }
})

/**
 * Has the last step failed? The pill then takes the color of an error.
 */
const failed = computed(() => update.phase === 'failed')

/**
 * Is something running that the pill shows with a spinner?
 */
const running = computed(() => update.active)
</script>

<template>
  <popover-root v-if="update.offered" v-model:open="update.popoverOpen">
    <popover-trigger as-child>
      <button
        type="button"
        class="inline-flex h-6 shrink-0 cursor-pointer items-center gap-1 rounded-full px-2 text-xs leading-none font-medium select-none"
        :class="
          failed
            ? 'bg-error/15 text-error hover:bg-error hover:text-on-primary data-[state=open]:bg-error data-[state=open]:text-on-primary'
            : 'bg-primary/15 text-primary hover:bg-primary hover:text-on-primary data-[state=open]:bg-primary data-[state=open]:text-on-primary'
        "
        :aria-label="label"
      >
        <loader-circle v-if="running" class="size-3 animate-spin" aria-hidden="true" />
        <triangle-alert v-else-if="failed" class="size-3" aria-hidden="true" />
        <circle-arrow-up v-else class="size-3" aria-hidden="true" />
        {{ label }}
      </button>
    </popover-trigger>
    <popover-portal>
      <popover-content
        align="start"
        :side-offset="OFFSET"
        class="z-50 flex max-h-(--reka-popover-content-available-height) w-200 max-w-(--reka-popover-content-available-width) flex-col rounded-overlay border border-line bg-surface text-base shadow-lg"
      >
        <update-popover />
      </popover-content>
    </popover-portal>
  </popover-root>
</template>
