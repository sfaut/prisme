/**
 * Settings of the user: default row limit and allowed choices, read-only
 * mode of the query sessions and the writes they allow, retention of the
 * console, indentation of the SQL editor and delay before the save of its
 * text, longest text of a `GROUP_CONCAT`
 * of the Pivoteur, reading of the remote databases, sizes of the notebooks,
 * language of the interface.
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

/**
 * Preferences of the notebooks until the settings of the user are read: the
 * defaults of the server.
 */
export const DEFAULT_NOTEBOOK = {
  sqlLines: 10,
  resultRows: 8,
  widthPercent: 100,
  linkLevels: 10,
  linkGap: 3,
}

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
   * Preferences of the notebooks: largest automatic height of the SQL of a
   * cell in lines, height of a result in rows, width of the column of a new
   * notebook in percent, links drawn side by side in the list of the cells and
   * gap between two of them in pixels.
   */
  const notebook = computed(() => ({
    sqlLines: settings.value?.notebook_sql_lines ?? DEFAULT_NOTEBOOK.sqlLines,
    resultRows: settings.value?.notebook_result_rows ?? DEFAULT_NOTEBOOK.resultRows,
    widthPercent: settings.value?.notebook_width_percent ?? DEFAULT_NOTEBOOK.widthPercent,
    linkLevels: settings.value?.notebook_link_levels ?? DEFAULT_NOTEBOOK.linkLevels,
    linkGap: settings.value?.notebook_link_gap ?? DEFAULT_NOTEBOOK.linkGap,
  }))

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
      remote_max_megabytes: current.remote_max_megabytes,
      remote_cache_days: current.remote_cache_days,
      notebook_sql_lines: current.notebook_sql_lines,
      notebook_result_rows: current.notebook_result_rows,
      notebook_width_percent: current.notebook_width_percent,
      notebook_link_levels: current.notebook_link_levels,
      notebook_link_gap: current.notebook_link_gap,
      charts: current.charts,
      time_zone: current.time_zone,
      zoned_text: current.zoned_text,
      language: current.language,
      ...change,
    })
    await applyLanguage()
  }

  return { settings, editorSaveMs, notebook, load, update }
})
