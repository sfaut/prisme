<!--
  Content of the popover of the update, opened from its pill (`UpdatePill`):
  the version offered with its date and size, the breaking changes of the
  versions between this one and the executable, the notes of its release
  and, at the foot, the one action that moves the installation forward
  (Télécharger, Installer, Installer quand même), with "Plus tard" and
  "Ignorer cette version".

  The installation is that of the server (`stores/update.ts`, `updater/install.rs`): the popover
  shows its phase, the share downloaded, the work that an installation
  would cut, and why Prisme cannot install by itself (a container, a folder it cannot write).
-->
<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { InstallBlock } from '@/api/generated/InstallBlock'
import type { Message } from '@/api/messages'
import { formatBytes, formatDate, formatPercent } from '@/utils/format'
import { useUpdateStore } from '@/stores/update'

import ReleaseNotes from './ReleaseNotes.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'

const update = useUpdateStore()
const { t } = useI18n()

/**
 * Description of the version offered; the pill shows the popover only with one.
 */
const available = computed(() => update.available)

/**
 * State of the installation.
 */
const install = computed(() => update.info?.install ?? null)

/**
 * Date and size of the download, in one sentence; without a size when the
 * release has no executable of this platform.
 */
const meta = computed(() => {
  const version = available.value
  if (version === null) {
    return ''
  }
  const date = formatDate(version.published_at)
  return version.size > 0
    ? t('update.popover.meta', { date, size: formatBytes(version.size) })
    : t('update.popover.meta_without_size', { date })
})

/**
 * Why Prisme cannot install an update by itself, in a sentence; empty when it can.
 *
 * @param block Reason given by the server.
 */
function blockText(block: InstallBlock | null): string {
  switch (block) {
    case 'container':
      return t('update.block.container')
    case 'read_only_folder':
      return t('update.block.read_only_folder')
    case 'unsupported_platform':
      return t('update.block.unsupported_platform')
    default:
      return ''
  }
}

/**
 * The work in progress that an installation would cut, in a sentence; empty when nothing runs.
 */
const busyText = computed(() => {
  const busy = install.value?.busy
  if (!busy) {
    return ''
  }
  const parts = [
    busy.statements > 0
      ? t('update.busy.statements', { count: busy.statements }, busy.statements)
      : '',
    busy.transactions > 0
      ? t('update.busy.transactions', { count: busy.transactions }, busy.transactions)
      : '',
    busy.exports > 0 ? t('update.busy.exports', { count: busy.exports }, busy.exports) : '',
  ].filter((part) => part !== '')
  return parts.join(', ')
})

/**
 * Message of the failure of the last step: the server's reason, kept apart as an answer.
 */
const failure = computed<Message | null>(() => {
  if (update.error !== null) {
    return update.error
  }
  if (install.value?.phase === 'failed') {
    return {
      text: t('update.popover.failed'),
      answer: { author: t('update.popover.failed_author'), text: install.value.error },
    }
  }
  return null
})

/**
 * Can the user start the download? Only from a state that has nothing under way or ready, and
 * where Prisme can install.
 */
const canDownload = computed(
  () =>
    available.value?.installable === true && (update.phase === 'idle' || update.phase === 'failed'),
)

/**
 * Is the version downloaded and checked, ready to install?
 */
const ready = computed(() => update.phase === 'ready')

/**
 * Does the user have to confirm, as work is running that the installation would cut?
 */
const needsConfirmation = computed(() => ready.value && busyText.value !== '')

/**
 * Is the download or the installation running?
 */
const working = computed(() => update.active)

/**
 * Share of the download, in percent, as a style width.
 */
const barWidth = computed(() => `${Math.round(update.progress * 100)}%`)
</script>

<template>
  <div v-if="available" class="flex min-h-0 flex-col">
    <div class="flex flex-col gap-1 border-b border-line px-5 py-4">
      <h2 class="text-lg font-semibold text-fg-strong">
        {{ $t('update.popover.title', { version: available.version }) }}
      </h2>
      <p class="text-sm text-fg-secondary">{{ meta }}</p>
    </div>

    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-4">
      <div
        v-if="available.breaking.length > 0"
        class="flex flex-col gap-2 rounded-control border border-warning bg-warning/10 p-3"
      >
        <h3 class="font-semibold text-fg-strong">{{ $t('update.popover.breaking.title') }}</h3>
        <ul class="flex flex-col gap-1">
          <li v-for="change in available.breaking" :key="`${change.version}-${change.text}`">
            {{ $t('update.popover.breaking.item', { version: change.version, text: change.text }) }}
          </li>
        </ul>
      </div>

      <release-notes v-if="available.notes_html" :html="available.notes_html" />
      <p v-else class="text-fg-secondary">{{ $t('update.popover.notes_empty') }}</p>
    </div>

    <div class="flex flex-col gap-3 border-t border-line px-5 py-4">
      <ui-message v-if="failure" tone="error" :message="failure" />
      <ui-message
        v-if="install?.block"
        tone="info"
        :message="{ text: blockText(install.block), answer: null }"
      />
      <ui-message
        v-if="needsConfirmation"
        tone="warning"
        :message="{
          text: $t('update.busy.message', { work: busyText }),
          answer: null,
        }"
      />
      <p v-if="install?.waiting && !needsConfirmation" class="text-sm text-fg-secondary">
        {{ $t('update.busy.waiting') }}
      </p>

      <div
        v-if="update.phase === 'downloading'"
        class="flex flex-col gap-2"
        role="progressbar"
        :aria-valuenow="Math.round(update.progress * 100)"
        aria-valuemin="0"
        aria-valuemax="100"
        :aria-label="$t('update.popover.downloading')"
      >
        <div class="h-2 w-full rounded-full bg-surface-strong">
          <div class="h-2 rounded-full bg-primary" :style="{ width: barWidth }" />
        </div>
        <span class="text-sm text-fg-secondary">{{ formatPercent(update.progress) }}</span>
      </div>

      <div class="flex flex-wrap items-center justify-between gap-3">
        <ui-button
          v-if="!working"
          :label="$t('update.popover.ignore')"
          variant="ghost"
          @click="update.ignore()"
        />
        <div class="flex flex-wrap items-center gap-3">
          <ui-button
            v-if="!working"
            :label="$t('update.popover.later')"
            @click="update.popoverOpen = false"
          />
          <ui-button
            v-if="canDownload"
            :label="$t('update.popover.download')"
            variant="solid"
            tone="primary"
            @click="update.download()"
          />
          <ui-button
            v-else-if="ready"
            :label="
              needsConfirmation ? $t('update.popover.install_anyway') : $t('update.popover.install')
            "
            variant="solid"
            :tone="needsConfirmation ? 'error' : 'primary'"
            @click="update.install(needsConfirmation)"
          />
          <ui-button
            v-else-if="working"
            :label="
              update.phase === 'downloading'
                ? $t('update.popover.downloading')
                : $t('update.popover.installing')
            "
            variant="solid"
            tone="primary"
            loading
          />
        </div>
      </div>
    </div>
  </div>
</template>
