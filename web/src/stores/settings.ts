/**
 * Settings of the user: default row limit and allowed choices, read-only
 * mode of the query sessions and the writes they allow, retention of the
 * console, indentation of the SQL editor and delay before the save of its
 * text, longest text of a `GROUP_CONCAT`
 * of the Pivoteur, reading of the remote databases, language of the interface.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import type { Settings } from '@/api/generated/Settings'
import type { SettingsUpdate } from '@/api/generated/SettingsUpdate'
import { getSettings, updateSettings } from '@/api/settings'
import { i18n, setupLanguage } from '@/i18n'

/**
 * Delay between the last change of the text of an editor and its save, in
 * milliseconds, until the settings of the user are read: the default of the
 * server.
 */
export const DEFAULT_SAVE_DELAY_MS = 1000

export const useSettingsStore = defineStore('settings', () => {
  /**
   * Settings read from the server, `null` before the first load.
   */
  const settings = ref<Settings | null>(null)

  /**
   * Delay between the last change of the text of an editor and its save, in
   * milliseconds (`editor_save_ms`); the display of the editor, which holds
   * the position of the cursor in the text, waits as long.
   */
  const editorSaveMs = computed(() => settings.value?.editor_save_ms ?? DEFAULT_SAVE_DELAY_MS)

  /**
   * Loads the settings from the server.
   */
  async function load(): Promise<void> {
    settings.value = await getSettings()
    await applyLanguage()
  }

  /**
   * Shows the interface in the language of the settings: the one the user chose, otherwise the
   * first language of the browser that Prisme has.
   */
  function applyLanguage(): Promise<void> {
    return setupLanguage(settings.value?.language || null)
  }

  /**
   * Changes some settings, the others keeping their current value.
   *
   * @param change Settings to change.
   * @throws {Error} If the settings are not loaded yet.
   * @throws {ApiError} If a value is not allowed.
   */
  async function update(change: Partial<SettingsUpdate>): Promise<void> {
    const current = settings.value
    if (current === null) {
      throw new Error(i18n.global.t('app.settings_not_loaded'))
    }
    settings.value = await updateSettings({
      row_limit: current.row_limit,
      read_only_session: current.read_only_session,
      allowed_writes: current.allowed_writes,
      qualified_names: current.qualified_names,
      history_retention_days: current.history_retention_days,
      debug_retention_days: current.debug_retention_days,
      closed_editors_retention_days: current.closed_editors_retention_days,
      indent_size: current.indent_size,
      editor_save_ms: current.editor_save_ms,
      editor_max_megabytes: current.editor_max_megabytes,
      concat_max_bytes: current.concat_max_bytes,
      pivot_refresh_ms: current.pivot_refresh_ms,
      remote_connect_timeout_seconds: current.remote_connect_timeout_seconds,
      remote_download_timeout_minutes: current.remote_download_timeout_minutes,
      remote_max_mebibytes: current.remote_max_mebibytes,
      remote_cache_days: current.remote_cache_days,
      time_zone: current.time_zone,
      zoned_text: current.zoned_text,
      language: current.language,
      ...change,
    })
    await applyLanguage()
  }

  return { settings, editorSaveMs, load, update }
})
