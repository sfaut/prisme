<!--
  Section "Mises à jour" of the preferences: whether Prisme checks for a
  newer version, what it does with one (warn only, download and offer the
  installation, install by itself when no work runs), the version the user
  ignores, the date of the last check with its "Vérifier maintenant", and
  the return to the previous version.

  The three settings are those of the window's single save (`v-model`, a copy
  of the saved ones); the checks and the return act at once, as they save nothing.
-->
<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { InstallMode } from '@/api/generated/InstallMode'
import type { UpdateSettings } from '@/api/generated/UpdateSettings'
import { formatElapsed } from '@/utils/format'
import { useUpdateStore } from '@/stores/update'

import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSettingGroup from '@/components/ui/UiSettingGroup.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'

/**
 * Settings being edited.
 */
const settings = defineModel<UpdateSettings>({ required: true })

const update = useUpdateStore()
const { t } = useI18n()

/**
 * What Prisme does with a newer version, with the label of each choice.
 */
const modeItems = computed<{ label: string; value: InstallMode }[]>(() => [
  { label: t('update.preferences.mode.warn'), value: 'warn' },
  { label: t('update.preferences.mode.offer'), value: 'offer' },
  { label: t('update.preferences.mode.auto'), value: 'auto' },
])

/**
 * When the last check ended, as a phrase; without a date, the text of a check not made yet or
 * that failed.
 */
const lastCheck = computed(() => {
  const info = update.info
  if (info === null || info.checked_at === 0) {
    return t('update.preferences.last_check.never')
  }
  return t('update.preferences.last_check.at', { elapsed: formatElapsed(info.checked_at) })
})

/**
 * Is the check disabled for the whole run (`--no-update-check`)?
 */
const disabled = computed(() => update.info?.enabled === false)

/**
 * Can the previous version be put back?
 */
const canRevert = computed(() => update.info?.install.can_revert === true)

/**
 * Is a check running?
 */
const checking = ref(false)

/**
 * Checks now. A version found shows its pill; the date of the check, here, tells the rest.
 */
async function checkNow(): Promise<void> {
  checking.value = true
  try {
    await update.check()
  } finally {
    checking.value = false
  }
}
</script>

<template>
  <ui-message
    v-if="disabled"
    tone="info"
    :message="{ text: t('update.preferences.disabled'), answer: null }"
  />
  <ui-setting-group
    :title="t('update.preferences.group.search.label')"
    :description="t('update.preferences.group.search.description')"
    ><ui-setting-list>
      <ui-setting-row
        :label="t('update.preferences.check.label')"
        :description="t('update.preferences.check.description')"
        for="preferences-update-check"
      >
        <ui-switch id="preferences-update-check" v-model="settings.check" :disabled="disabled" />
      </ui-setting-row>
      <ui-setting-row
        :label="t('update.preferences.mode.label')"
        :description="t('update.preferences.mode.description')"
        for="preferences-update-mode"
      >
        <ui-select
          id="preferences-update-mode"
          v-model="settings.mode"
          :items="modeItems"
          :label="t('update.preferences.mode.label')"
          class="w-72"
        />
      </ui-setting-row>
      <ui-setting-row
        v-if="settings.ignored_version !== ''"
        :label="t('update.preferences.ignored.label')"
        :description="
          t('update.preferences.ignored.description', { version: settings.ignored_version })
        "
      >
        <ui-button
          :label="t('update.preferences.ignored.reset')"
          @click="settings.ignored_version = ''"
        />
      </ui-setting-row>
      <ui-setting-row
        :label="t('update.preferences.last_check.label')"
        :description="
          update.info?.error
            ? t('update.preferences.last_check.failed', { elapsed: lastCheck })
            : lastCheck
        "
      >
        <ui-button
          :label="t('update.preferences.last_check.now')"
          :disabled="disabled"
          :loading="checking"
          @click="checkNow()"
        />
      </ui-setting-row> </ui-setting-list
  ></ui-setting-group>
  <ui-setting-group
    v-if="canRevert"
    :title="t('update.preferences.group.revert.label')"
    :description="t('update.preferences.group.revert.description')"
    ><ui-setting-list
      ><ui-setting-row
        :label="t('update.preferences.revert.label')"
        :description="t('update.preferences.revert.description')"
      >
        <ui-button
          :label="t('update.preferences.revert.action')"
          tone="error"
          @click="update.revert()"
        />
      </ui-setting-row> </ui-setting-list
  ></ui-setting-group>
  <ui-message v-if="update.error" tone="error" :message="update.error" />
</template>
