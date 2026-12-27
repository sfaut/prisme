<!--
  Section "Versions" of the preferences: the version installed, with its
  platform and a button that copies both for a report of a problem, then the
  history of the versions on a vertical timeline, the most recent on top.

  A node marks each version: filled for the one installed, hollow in the
  primary color for a newer one (with a "disponible" pill), plain for an older
  one; the line that joins the nodes is the border of a box. The ten most recent versions
  are shown, the others stay behind "Voir les versions précédentes".
-->
<script setup lang="ts">
import { Copy } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessage } from '@/api/errorMessage'
import type { Message } from '@/api/messages'
import { formatDate } from '@/utils/format'
import { useUpdateStore } from '@/stores/update'
import { notify } from '@/components/ui/toasts'

import ReleaseNotes from './ReleaseNotes.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiSettingGroup from '@/components/ui/UiSettingGroup.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'

/**
 * Number of versions shown before the fold.
 */
const SHOWN = 10

const update = useUpdateStore()
const { t } = useI18n()

/**
 * Error of the reading of the history, `null` if none.
 */
const error = ref<Message | null>(null)

/**
 * Are the older versions unfolded?
 */
const unfolded = ref(false)

/**
 * The versions shown: the most recent ones, or all once unfolded.
 */
const shown = computed(() => (unfolded.value ? update.versions : update.versions.slice(0, SHOWN)))

/**
 * Number of versions behind the fold.
 */
const hidden = computed(() => Math.max(0, update.versions.length - SHOWN))

/**
 * Text that identifies this Prisme in a report of a problem.
 */
const identity = computed(() => {
  const info = update.info
  return info === null ? '' : `Prisme v${info.current} (${info.platform})`
})

/**
 * Classes of the node of a version, by its status.
 *
 * @param status Where the version stands relative to the executable.
 */
function nodeClass(status: 'newer' | 'installed' | 'older'): string {
  switch (status) {
    case 'installed':
      return 'border-primary bg-primary'
    case 'newer':
      return 'border-primary bg-surface'
    default:
      return 'border-line bg-surface'
  }
}

/**
 * Copies the version and the platform.
 */
async function copyIdentity(): Promise<void> {
  try {
    await navigator.clipboard.writeText(identity.value)
    notify(t('update.versions.copied'))
  } catch {
    notify(t('update.versions.copy_refused'), 'error')
  }
}

onMounted(async () => {
  try {
    await update.loadVersions()
  } catch (failure) {
    error.value = errorMessage(failure)
  }
})
</script>

<template>
  <ui-setting-group
    :title="$t('update.versions.installed.label')"
    :description="$t('update.versions.installed.description')"
    ><ui-setting-list
      ><ui-setting-row :label="identity">
        <ui-button
          :icon="Copy"
          :label="$t('update.versions.copy')"
          @click="copyIdentity"
        /> </ui-setting-row></ui-setting-list
  ></ui-setting-group>

  <ui-message v-if="error" tone="error" :message="error" />

  <ui-setting-group
    :title="$t('update.versions.history.label')"
    :description="$t('update.versions.history.description')"
  >
    <ol class="flex flex-col">
      <li
        v-for="(entry, index) in shown"
        :key="entry.version"
        class="grid grid-cols-[auto_1fr] gap-x-4"
      >
        <div class="flex flex-col items-center" aria-hidden="true">
          <!-- One line of the title high (`text-lg`), which centers the node on the version. -->
          <span class="flex h-lh items-center text-lg">
            <span class="size-3 rounded-full border-2" :class="nodeClass(entry.status)" />
          </span>
          <span v-if="index < shown.length - 1 || hidden > 0" class="flex-1 border-s border-line" />
        </div>
        <div class="flex min-w-0 flex-col gap-3 pb-6">
          <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <h4 class="text-lg font-semibold text-fg-strong">{{ `v${entry.version}` }}</h4>
            <span class="text-sm text-fg-faint">{{ formatDate(entry.date) }}</span>
            <span
              v-if="entry.status === 'newer'"
              class="rounded-full bg-primary/15 px-2 text-xs leading-5 font-medium text-primary"
            >
              {{ $t('update.versions.available') }}
            </span>
            <span
              v-else-if="entry.status === 'installed'"
              class="rounded-full bg-surface-strong px-2 text-xs leading-5 font-medium text-fg-secondary"
            >
              {{ $t('update.versions.current') }}
            </span>
          </div>
          <release-notes v-if="entry.notes_html" :html="entry.notes_html" class="max-w-prose" />
        </div>
      </li>
    </ol>

    <div v-if="hidden > 0 && !unfolded" class="flex">
      <ui-button
        :label="$t('update.versions.previous', { count: hidden }, hidden)"
        @click="unfolded = true"
      />
    </div>
  </ui-setting-group>
</template>
