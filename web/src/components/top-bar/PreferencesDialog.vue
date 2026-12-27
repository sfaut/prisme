<!--
  Window of the preferences, the settings saved on the server, in sections
  chosen in a list on the left (Reka UI's vertical `Tabs`: arrow keys, state
  read by screen readers). The user's profile has its own window
  (`ProfileDialog`).

  - Langue: French only for now, the interface staying in French until it is
    made multilingual (see `docs/ideas/QUESTIONS.md`); the planned languages are
    listed, inactive, and the choice is not saved yet.
  - Requêtes: the default row limit (shared with the choice in each SQL
    cell); under "Dates et heures", the time zone of the sessions of the
    engines that keep one per session (DuckDB), a name of the IANA database
    offered from those the browser knows, empty for that of the system, and
    the text of a timestamp with time zone, in that zone or in UTC
    (`docs/roadmaps/DUCKDB.md`, decision 41).
  - Protections: the read-only sessions, the statements (`DROP`, `TRUNCATE`)
    that must name the database of their object, and the writes allowed by
    kind (greyed out while the sessions are read-only: the database would
    refuse them). Their labels name no engine; the tooltips name those a
    switch concerns.
  - Éditeur SQL: the indentation, in spaces, the delay between the last
    change of the text and its save, in seconds (saved in milliseconds), the
    largest text saved, in megabytes, and the days a closed editor stays
    reopenable before its purge.
  - Pivoteur: the longest text of a `GROUP_CONCAT`, in bytes, and the
    shortest delay between two computations during the reception of the
    rows, in seconds (saved in milliseconds).
  - Graphiques: the settings of the charts and the palettes of the user, beside
    a preview (`PreferencesCharts`).
  - Console: the retention of the history and of the debug log, in days.
  - Bases distantes: the reading of the databases on a web server, the
    timeouts of the connection and of a download, the largest file, and the
    days after which an unused copy leaves the cache.

  Each setting is a row, its description in sight under its name
  (`UiSettingRow`). One save for the whole window. Window, fields and buttons of Prisme (`ui/`).
-->
<script setup lang="ts">
import {
  ChartNoAxesCombined,
  Code,
  Database,
  Globe,
  Grid2x2,
  History,
  Languages,
  NotebookText,
  RefreshCw,
  ShieldCheck,
  SquareTerminal,
} from '@lucide/vue'
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'
import { type Component, computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessage } from '@/api/errorMessage'
import type { ChartPreferences } from '@/api/generated/ChartPreferences'
import type { QualifiedKind } from '@/api/generated/QualifiedKind'
import type { ZonedText } from '@/api/generated/ZonedText'
import type { WriteKind } from '@/api/generated/WriteKind'
import { formatRowCount } from '@/api/querySession/labels'
import { WRITE_KIND_COUNT } from '@/api/writeKinds'
import { LANGUAGES } from '@/i18n'
import { DEFAULT_NOTEBOOK, DEFAULT_SAVE_DELAY_MS, useSettingsStore } from '@/stores/settings'
import { useUpdateStore } from '@/stores/update'
import type { UpdateSettings } from '@/api/generated/UpdateSettings'

import PreferencesQualifiedNames from './PreferencesQualifiedNames.vue'
import PreferencesWrites from './PreferencesWrites.vue'
import PreferencesUpdates from '@/components/update/PreferencesUpdates.vue'
import PreferencesVersions from '@/components/update/PreferencesVersions.vue'
import PreferencesCharts from '@/components/chart/PreferencesCharts.vue'
import type { PaletteDraft } from '@/components/chart/settings/paletteDraft'
import { DEFAULT_INDENT_SIZE } from '@/components/editor/editorIndent'
import { DEFAULT_REFRESH_MS } from '@/components/pivot/pivotClient'
import { DEFAULT_CONCAT_MAX_BYTES } from '@/components/pivot/pivotEngine'
import UiMessage from '@/components/ui/UiMessage.vue'
import { flagIcon } from '@/components/ui/flagIcon'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'
import { type Message } from '@/api/messages'

/**
 * Window open or closed.
 */
const open = defineModel<boolean>('open', { required: true })

const settings = useSettingsStore()
const update = useUpdateStore()
const { t } = useI18n()

/**
 * Sections of the window.
 */
type Section =
  | 'language'
  | 'queries'
  | 'writes'
  | 'editor'
  | 'notebook'
  | 'charts'
  | 'pivot'
  | 'console'
  | 'remote'
  | 'updates'
  | 'versions'

/**
 * Sections in the list, with their name, icon and description.
 */
const SECTIONS = computed<
  { value: Section; label: string; icon: Component; description: string }[]
>(() => [
  {
    value: 'language',
    label: t('top-bar.preferences.section.language.label'),
    icon: Languages,
    description: t('top-bar.preferences.section.language.description'),
  },
  {
    value: 'queries',
    label: t('top-bar.preferences.section.queries.label'),
    icon: Database,
    description: t('top-bar.preferences.section.queries.description'),
  },
  {
    value: 'writes',
    label: t('top-bar.preferences.section.writes.label'),
    icon: ShieldCheck,
    description: t('top-bar.preferences.section.writes.description'),
  },
  {
    value: 'editor',
    label: t('top-bar.preferences.section.editor.label'),
    icon: Code,
    description: t('top-bar.preferences.section.editor.description'),
  },
  {
    value: 'notebook',
    label: t('top-bar.preferences.section.notebook.label'),
    icon: NotebookText,
    description: t('top-bar.preferences.section.notebook.description'),
  },
  {
    value: 'charts',
    label: t('top-bar.preferences.section.charts.label'),
    icon: ChartNoAxesCombined,
    description: t('top-bar.preferences.section.charts.description'),
  },
  {
    value: 'pivot',
    label: t('top-bar.preferences.section.pivot.label'),
    icon: Grid2x2,
    description: t('top-bar.preferences.section.pivot.description'),
  },
  {
    value: 'console',
    label: t('top-bar.preferences.section.console.label'),
    icon: SquareTerminal,
    description: t('top-bar.preferences.section.console.description'),
  },
  {
    value: 'remote',
    label: t('top-bar.preferences.section.remote.label'),
    icon: Globe,
    description: t('top-bar.preferences.section.remote.description'),
  },
  {
    value: 'updates',
    label: t('update.section.updates.label'),
    icon: RefreshCw,
    description: t('update.section.updates.description'),
  },
  {
    value: 'versions',
    label: t('update.section.versions.label'),
    icon: History,
    description: t('update.section.versions.description'),
  },
])

/**
 * Section shown: the first at the first opening, then the last one chosen.
 */
const section = ref<Section>('language')

/**
 * Choice of the language that stands for the language of the browser: the select cannot take an
 * empty value, the setting does (`language` is empty).
 */
const AUTOMATIC_LANGUAGE = 'automatic'

/**
 * Language chosen: a code of `LANGUAGES`, or `AUTOMATIC_LANGUAGE`.
 */
const language = ref<string>(AUTOMATIC_LANGUAGE)

/**
 * Choices of the language: the automatic one, then each language of Prisme by its name, with its
 * flag.
 */
const languageItems = computed(() => [
  {
    label: t('top-bar.preferences.language.automatic'),
    value: AUTOMATIC_LANGUAGE,
    icon: Languages,
  },
  ...LANGUAGES.map((item) => ({
    label: item.name,
    value: item.code,
    icon: flagIcon(item.code),
  })),
])

/**
 * Default row limit and retention of the console, in days.
 */
const DEFAULT_ROW_LIMIT = 1000
const DEFAULT_RETENTION = 30

/**
 * Default days a closed editor stays reopenable.
 */
const DEFAULT_CLOSED_EDITORS_RETENTION = 1

/**
 * Bounds of a retention, in days: the server checks the same.
 */
const RETENTION_MIN = 1
const RETENTION_MAX = 3650

/**
 * Bounds of the indentation, in spaces: the server checks the same.
 */
const INDENT_MIN = 1
const INDENT_MAX = 8

/**
 * Bounds of the delay before the save of the text of an editor, in seconds,
 * and the step of its input: the server checks the same bounds, in
 * milliseconds.
 */
const SAVE_MIN_SECONDS = 0.1
const SAVE_MAX_SECONDS = 10
const SAVE_STEP_SECONDS = 0.1

/**
 * Default value and bounds of the largest text of an editor that is saved,
 * in megabytes (10^6 bytes): the server checks the same bounds.
 */
const EDITOR_SIZE = { default: 10, min: 1, max: 50 }

/**
 * Bounds of the longest text of a `GROUP_CONCAT`, in bytes: the server checks the same.
 */
const CONCAT_MIN = 100
const CONCAT_MAX = 1_000_000

/**
 * Bounds of the delay between two computations of the Pivoteur, in seconds,
 * and the step of its input: the server checks the same bounds, in
 * milliseconds.
 */
const REFRESH_MIN_SECONDS = 0.2
const REFRESH_MAX_SECONDS = 60
const REFRESH_STEP_SECONDS = 0.1

/**
 * Default values and bounds of the reading of the remote databases: wait
 * for the connection in seconds, for a download in minutes, largest file in
 * megabytes, days of an unused copy in the cache. The server checks the same
 * bounds.
 */
const REMOTE = {
  connect: { default: 10, min: 1, max: 300 },
  download: { default: 5, min: 1, max: 1_440 },
  size: { default: 1_000, min: 1, max: 100_000 },
  cache: { default: 30, min: 1, max: 3_650 },
}

/**
 * Bounds of the sizes of the notebooks: largest automatic height of the SQL
 * in lines, height of a result in rows, width of a new notebook in percent,
 * links side by side in the list of the cells, their gap in pixels.
 * The server checks the same bounds.
 */
const NOTEBOOK = {
  sql: { min: 4, max: 50 },
  result: { min: 3, max: 50 },
  width: { min: 50, max: 100 },
  linkLevels: { min: 1, max: 20 },
  linkGap: { min: 2, max: 8 },
}

/**
 * Longest name of a time zone, in characters: the server checks the same.
 */
const TIME_ZONE_MAX = 64

/**
 * Names of the time zones offered while typing, those the browser knows
 * (`Intl`): the engine of the session checks the name typed.
 */
const TIME_ZONES = Intl.supportedValuesOf('timeZone')

/**
 * Texts of a timestamp with time zone, with their labels.
 */
const ZONED_TEXT_ITEMS = computed<{ label: string; value: ZonedText }[]>(() => [
  { label: t('top-bar.preferences.zoned.session'), value: 'session' },
  { label: t('top-bar.preferences.zoned.utc'), value: 'utc' },
])

/**
 * Current input of the settings: the row limit, the read-only mode, the
 * allowed writes, the indentation, the longest text of a `GROUP_CONCAT` and
 * the retentions; the delay before the save of the text and that of the
 * Pivoteur are typed in seconds (`saveSeconds`, `refreshSeconds`).
 */
const form = reactive({
  row_limit: DEFAULT_ROW_LIMIT,
  read_only_session: true,
  allowed_writes: [] as WriteKind[],
  qualified_names: [] as QualifiedKind[],
  indent_size: DEFAULT_INDENT_SIZE,
  editor_max_megabytes: EDITOR_SIZE.default,
  concat_max_bytes: DEFAULT_CONCAT_MAX_BYTES,
  history_retention_days: DEFAULT_RETENTION,
  debug_retention_days: DEFAULT_RETENTION,
  closed_editors_retention_days: DEFAULT_CLOSED_EDITORS_RETENTION,
  remote_connect_timeout_seconds: REMOTE.connect.default,
  remote_download_timeout_minutes: REMOTE.download.default,
  remote_max_megabytes: REMOTE.size.default,
  remote_cache_days: REMOTE.cache.default,
  notebook_sql_lines: DEFAULT_NOTEBOOK.sqlLines,
  notebook_result_rows: DEFAULT_NOTEBOOK.resultRows,
  notebook_width_percent: DEFAULT_NOTEBOOK.widthPercent,
  notebook_link_levels: DEFAULT_NOTEBOOK.linkLevels,
  notebook_link_gap: DEFAULT_NOTEBOOK.linkGap,
  time_zone: '',
  zoned_text: 'session' as ZonedText,
  charts: { values: {}, palettes: [] } as ChartPreferences,
})

/**
 * Palette being made in the section of the charts, `null` for none: the window waits for it to be
 * kept or left before it saves.
 */
const paletteDraft = ref<PaletteDraft | null>(null)

/**
 * Delay between the last change of the text of an editor and its save, as
 * typed, in seconds.
 */
const saveSeconds = ref(DEFAULT_SAVE_DELAY_MS / 1000)

/**
 * Shortest delay between two computations of the Pivoteur during the
 * reception, as typed, in seconds.
 */
const refreshSeconds = ref(DEFAULT_REFRESH_MS / 1000)

/**
 * Settings of the update being edited, `null` until they are read.
 */
const updateForm = ref<UpdateSettings | null>(null)

/**
 * Error of the last load or save, `null` if none.
 */
const error = ref<Message | null>(null)

/**
 * A save is running.
 */
const saving = ref(false)

/**
 * Choices of the row limit, with their labels.
 */
const rowLimitItems = computed(() =>
  (settings.settings?.row_limit_choices ?? []).map((value) => ({
    label: formatRowCount(value, null),
    value,
  })),
)

/**
 * What the writes allowed do, under their name: nothing while the sessions
 * are read-only, else how many there are.
 */
const writesDescription = computed(() => {
  if (form.read_only_session) {
    return t('top-bar.preferences.writes.read_only')
  }
  const count = form.allowed_writes.length
  return count === 0
    ? t('top-bar.preferences.writes.none')
    : t('top-bar.preferences.writes.count', { count, total: WRITE_KIND_COUNT })
})

/**
 * Loads the settings in the window each time it opens, so
 * that it starts from the saved values.
 */
watch(open, async (isOpen) => {
  if (!isOpen) {
    return
  }
  error.value = null
  if (update.versionsRequested) {
    section.value = 'versions'
    update.versionsRequested = false
  }
  try {
    await settings.load()
    await update.loadSettings()
  } catch (failure) {
    error.value = errorMessage(failure)
    return
  }
  updateForm.value = update.settings === null ? null : { ...update.settings }
  form.row_limit = settings.settings?.row_limit ?? DEFAULT_ROW_LIMIT
  form.read_only_session = settings.settings?.read_only_session ?? true
  form.allowed_writes = [...(settings.settings?.allowed_writes ?? [])]
  form.qualified_names = [...(settings.settings?.qualified_names ?? [])]
  form.indent_size = settings.settings?.indent_size ?? DEFAULT_INDENT_SIZE
  form.editor_max_megabytes = settings.settings?.editor_max_megabytes ?? EDITOR_SIZE.default
  form.concat_max_bytes = settings.settings?.concat_max_bytes ?? DEFAULT_CONCAT_MAX_BYTES
  form.history_retention_days = settings.settings?.history_retention_days ?? DEFAULT_RETENTION
  form.debug_retention_days = settings.settings?.debug_retention_days ?? DEFAULT_RETENTION
  form.closed_editors_retention_days =
    settings.settings?.closed_editors_retention_days ?? DEFAULT_CLOSED_EDITORS_RETENTION
  form.remote_connect_timeout_seconds =
    settings.settings?.remote_connect_timeout_seconds ?? REMOTE.connect.default
  form.remote_download_timeout_minutes =
    settings.settings?.remote_download_timeout_minutes ?? REMOTE.download.default
  form.remote_max_megabytes = settings.settings?.remote_max_megabytes ?? REMOTE.size.default
  form.remote_cache_days = settings.settings?.remote_cache_days ?? REMOTE.cache.default
  form.notebook_sql_lines = settings.notebook.sqlLines
  form.notebook_result_rows = settings.notebook.resultRows
  form.notebook_width_percent = settings.notebook.widthPercent
  form.notebook_link_levels = settings.notebook.linkLevels
  form.notebook_link_gap = settings.notebook.linkGap
  form.time_zone = settings.settings?.time_zone ?? ''
  const saved = settings.settings?.language ?? ''
  language.value = LANGUAGES.some((item) => item.code === saved) ? saved : AUTOMATIC_LANGUAGE
  form.zoned_text = settings.settings?.zoned_text ?? 'session'
  form.charts = settings.settings?.charts ?? { values: {}, palettes: [] }
  paletteDraft.value = null
  saveSeconds.value = (settings.settings?.editor_save_ms ?? DEFAULT_SAVE_DELAY_MS) / 1000
  refreshSeconds.value = (settings.settings?.pivot_refresh_ms ?? DEFAULT_REFRESH_MS) / 1000
})

/**
 * Saves the settings, then closes the window.
 */
async function save(): Promise<void> {
  saving.value = true
  error.value = null
  try {
    await settings.update({
      ...form,
      time_zone: form.time_zone.trim(),
      language: language.value === AUTOMATIC_LANGUAGE ? '' : language.value,
      allowed_writes: [...form.allowed_writes],
      qualified_names: [...form.qualified_names],
      editor_save_ms: Math.round(saveSeconds.value * 1000),
      pivot_refresh_ms: Math.round(refreshSeconds.value * 1000),
    })
    if (updateForm.value !== null) {
      await update.saveSettings(updateForm.value)
    }
    open.value = false
  } catch (failure) {
    error.value = errorMessage(failure)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <ui-dialog v-model:open="open" :title="$t('top-bar.preferences.title')" wide>
    <form id="preferences-form" class="flex min-h-0 flex-1" @submit.prevent="save">
      <tabs-root v-model="section" orientation="vertical" class="flex min-h-0 flex-1">
        <tabs-list
          class="flex w-60 shrink-0 flex-col gap-1 border-e border-line bg-surface-sunken p-3"
          :aria-label="$t('top-bar.preferences.sections')"
        >
          <tabs-trigger
            v-for="item in SECTIONS"
            :key="item.value"
            :value="item.value"
            class="group flex h-9 cursor-pointer items-center gap-3 rounded-control border border-transparent px-3 text-fg hover:bg-surface-strong hover:text-fg-strong data-[state=active]:border-line data-[state=active]:bg-surface data-[state=active]:font-medium data-[state=active]:text-fg-strong"
          >
            <component
              :is="item.icon"
              class="size-4 text-fg-secondary group-data-[state=active]:text-primary"
              aria-hidden="true"
            />
            {{ item.label }}
          </tabs-trigger>
        </tabs-list>

        <tabs-content
          v-for="item in SECTIONS"
          :key="item.value"
          :value="item.value"
          class="flex min-h-0 min-w-0 flex-1"
        >
          <preferences-charts
            v-if="item.value === 'charts'"
            v-model="form.charts"
            v-model:draft="paletteDraft"
          >
            <div class="flex flex-col gap-1">
              <h3 class="text-lg font-semibold text-fg-strong">{{ item.label }}</h3>
              <p class="text-sm text-fg-secondary">{{ item.description }}</p>
            </div>
            <ui-message v-if="error" tone="error" :message="error" />
          </preferences-charts>
          <div v-else class="flex min-h-0 min-w-0 flex-1 flex-col gap-6 overflow-y-auto px-8 py-6">
            <div class="flex flex-col gap-1">
              <h3 class="text-lg font-semibold text-fg-strong">{{ item.label }}</h3>
              <p class="text-sm text-fg-secondary">{{ item.description }}</p>
            </div>

            <ui-setting-list v-if="item.value === 'language'">
              <ui-setting-row
                :label="t('top-bar.preferences.language.label')"
                :description="t('top-bar.preferences.language.description')"
                for="preferences-language"
              >
                <ui-select
                  id="preferences-language"
                  v-model="language"
                  :items="languageItems"
                  :label="t('top-bar.preferences.language.label')"
                  class="w-53"
                />
              </ui-setting-row>
            </ui-setting-list>

            <template v-else-if="item.value === 'queries'">
              <ui-setting-list :title="$t('top-bar.preferences.group.results')">
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.row_limit.label')"
                  :description="$t('top-bar.preferences.row.row_limit.description')"
                  for="preferences-row-limit"
                >
                  <ui-select
                    id="preferences-row-limit"
                    v-model="form.row_limit"
                    :items="rowLimitItems"
                    :label="$t('top-bar.preferences.row.row_limit.label')"
                    class="w-53"
                  />
                </ui-setting-row>
              </ui-setting-list>
              <ui-setting-list :title="$t('top-bar.preferences.group.dates')">
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.time_zone.label')"
                  :description="$t('top-bar.preferences.row.time_zone.description')"
                  for="preferences-time-zone"
                >
                  <ui-input
                    id="preferences-time-zone"
                    v-model="form.time_zone"
                    :maxlength="TIME_ZONE_MAX"
                    :placeholder="$t('top-bar.preferences.time_zone.placeholder')"
                    list="preferences-time-zones"
                    spellcheck="false"
                    class="w-53"
                  />
                  <datalist id="preferences-time-zones">
                    <option v-for="zone in TIME_ZONES" :key="zone" :value="zone" />
                  </datalist>
                </ui-setting-row>
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.zoned_text.label')"
                  :description="$t('top-bar.preferences.row.zoned_text.description')"
                  for="preferences-zoned-text"
                >
                  <ui-select
                    id="preferences-zoned-text"
                    v-model="form.zoned_text"
                    :items="ZONED_TEXT_ITEMS"
                    :label="$t('top-bar.preferences.row.zoned_text.label')"
                    class="w-53"
                  />
                </ui-setting-row>
              </ui-setting-list>
            </template>

            <template v-else-if="item.value === 'writes'">
              <ui-setting-list>
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.read_only.label')"
                  :description="$t('top-bar.preferences.row.read_only.description')"
                  for="preferences-read-only"
                >
                  <ui-switch id="preferences-read-only" v-model="form.read_only_session" />
                </ui-setting-row>
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.qualified.label')"
                  :description="$t('top-bar.preferences.row.qualified.description')"
                  stacked
                >
                  <preferences-qualified-names v-model="form.qualified_names" />
                </ui-setting-row>
                <ui-setting-row
                  :label="$t('top-bar.preferences.row.writes.label')"
                  :description="writesDescription"
                  stacked
                >
                  <preferences-writes
                    v-model="form.allowed_writes"
                    :read-only="form.read_only_session"
                  />
                </ui-setting-row>
              </ui-setting-list>
            </template>

            <ui-setting-list v-else-if="item.value === 'editor'">
              <ui-setting-row
                :label="$t('top-bar.preferences.row.indent.label')"
                :description="$t('top-bar.preferences.row.indent.description')"
                for="preferences-indent"
              >
                <ui-input
                  id="preferences-indent"
                  v-model="form.indent_size"
                  type="number"
                  :min="INDENT_MIN"
                  :max="INDENT_MAX"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.spaces')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.save.label')"
                :description="$t('top-bar.preferences.row.save.description')"
                for="preferences-save"
              >
                <ui-input
                  id="preferences-save"
                  v-model="saveSeconds"
                  type="number"
                  :min="SAVE_MIN_SECONDS"
                  :max="SAVE_MAX_SECONDS"
                  :step="SAVE_STEP_SECONDS"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.seconds')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.size.label')"
                :description="$t('top-bar.preferences.row.size.description')"
                for="preferences-editor-size"
              >
                <ui-input
                  id="preferences-editor-size"
                  v-model="form.editor_max_megabytes"
                  type="number"
                  :min="EDITOR_SIZE.min"
                  :max="EDITOR_SIZE.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.megabytes')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.purge.label')"
                :description="$t('top-bar.preferences.row.purge.description')"
                for="preferences-closed-editors"
              >
                <ui-input
                  id="preferences-closed-editors"
                  v-model="form.closed_editors_retention_days"
                  type="number"
                  :min="RETENTION_MIN"
                  :max="RETENTION_MAX"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.days')
                }}</span>
              </ui-setting-row>
            </ui-setting-list>

            <ui-setting-list v-else-if="item.value === 'notebook'">
              <ui-setting-row
                :label="$t('top-bar.preferences.row.notebook_sql.label')"
                :description="$t('top-bar.preferences.row.notebook_sql.description')"
                for="preferences-notebook-sql"
              >
                <ui-input
                  id="preferences-notebook-sql"
                  v-model="form.notebook_sql_lines"
                  type="number"
                  :min="NOTEBOOK.sql.min"
                  :max="NOTEBOOK.sql.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.lines')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.notebook_result.label')"
                :description="$t('top-bar.preferences.row.notebook_result.description')"
                for="preferences-notebook-result"
              >
                <ui-input
                  id="preferences-notebook-result"
                  v-model="form.notebook_result_rows"
                  type="number"
                  :min="NOTEBOOK.result.min"
                  :max="NOTEBOOK.result.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.lines')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.notebook_width.label')"
                :description="$t('top-bar.preferences.row.notebook_width.description')"
                for="preferences-notebook-width"
              >
                <ui-input
                  id="preferences-notebook-width"
                  v-model="form.notebook_width_percent"
                  type="number"
                  :min="NOTEBOOK.width.min"
                  :max="NOTEBOOK.width.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.percent')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.notebook_link_levels.label')"
                :description="$t('top-bar.preferences.row.notebook_link_levels.description')"
                for="preferences-notebook-link-levels"
              >
                <ui-input
                  id="preferences-notebook-link-levels"
                  v-model="form.notebook_link_levels"
                  type="number"
                  :min="NOTEBOOK.linkLevels.min"
                  :max="NOTEBOOK.linkLevels.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.levels')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.notebook_link_gap.label')"
                :description="$t('top-bar.preferences.row.notebook_link_gap.description')"
                for="preferences-notebook-link-gap"
              >
                <ui-input
                  id="preferences-notebook-link-gap"
                  v-model="form.notebook_link_gap"
                  type="number"
                  :min="NOTEBOOK.linkGap.min"
                  :max="NOTEBOOK.linkGap.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.pixels')
                }}</span>
              </ui-setting-row>
            </ui-setting-list>

            <ui-setting-list v-else-if="item.value === 'pivot'">
              <ui-setting-row
                :label="$t('top-bar.preferences.row.concat.label')"
                :description="$t('top-bar.preferences.row.concat.description')"
                for="preferences-concat"
              >
                <ui-input
                  id="preferences-concat"
                  v-model="form.concat_max_bytes"
                  type="number"
                  :min="CONCAT_MIN"
                  :max="CONCAT_MAX"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.bytes')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.refresh.label')"
                :description="$t('top-bar.preferences.row.refresh.description')"
                for="preferences-refresh"
              >
                <ui-input
                  id="preferences-refresh"
                  v-model="refreshSeconds"
                  type="number"
                  :min="REFRESH_MIN_SECONDS"
                  :max="REFRESH_MAX_SECONDS"
                  :step="REFRESH_STEP_SECONDS"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.seconds')
                }}</span>
              </ui-setting-row>
            </ui-setting-list>

            <ui-setting-list v-else-if="item.value === 'console'">
              <ui-setting-row
                :label="$t('top-bar.preferences.row.history.label')"
                :description="$t('top-bar.preferences.row.history.description')"
                for="preferences-history"
              >
                <ui-input
                  id="preferences-history"
                  v-model="form.history_retention_days"
                  type="number"
                  :min="RETENTION_MIN"
                  :max="RETENTION_MAX"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.days')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.debug.label')"
                :description="$t('top-bar.preferences.row.debug.description')"
                for="preferences-debug"
              >
                <ui-input
                  id="preferences-debug"
                  v-model="form.debug_retention_days"
                  type="number"
                  :min="RETENTION_MIN"
                  :max="RETENTION_MAX"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.days')
                }}</span>
              </ui-setting-row>
            </ui-setting-list>

            <ui-setting-list v-else-if="item.value === 'remote'">
              <ui-setting-row
                :label="$t('top-bar.preferences.row.connect.label')"
                :description="$t('top-bar.preferences.row.connect.description')"
                for="preferences-remote-connect"
              >
                <ui-input
                  id="preferences-remote-connect"
                  v-model="form.remote_connect_timeout_seconds"
                  type="number"
                  :min="REMOTE.connect.min"
                  :max="REMOTE.connect.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.seconds')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.download.label')"
                :description="$t('top-bar.preferences.row.download.description')"
                for="preferences-remote-download"
              >
                <ui-input
                  id="preferences-remote-download"
                  v-model="form.remote_download_timeout_minutes"
                  type="number"
                  :min="REMOTE.download.min"
                  :max="REMOTE.download.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.minutes')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.largest.label')"
                :description="$t('top-bar.preferences.row.largest.description')"
                for="preferences-remote-size"
              >
                <ui-input
                  id="preferences-remote-size"
                  v-model="form.remote_max_megabytes"
                  type="number"
                  :min="REMOTE.size.min"
                  :max="REMOTE.size.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.megabytes')
                }}</span>
              </ui-setting-row>
              <ui-setting-row
                :label="$t('top-bar.preferences.row.cache.label')"
                :description="$t('top-bar.preferences.row.cache.description')"
                for="preferences-remote-cache"
              >
                <ui-input
                  id="preferences-remote-cache"
                  v-model="form.remote_cache_days"
                  type="number"
                  :min="REMOTE.cache.min"
                  :max="REMOTE.cache.max"
                  required
                  class="w-27"
                />
                <span class="w-18 text-fg-secondary">{{
                  $t('top-bar.preferences.unit.days')
                }}</span>
              </ui-setting-row>
            </ui-setting-list>
            <preferences-updates
              v-else-if="item.value === 'updates' && updateForm"
              v-model="updateForm"
            />
            <preferences-versions v-else-if="item.value === 'versions'" />
            <ui-message v-if="error" tone="error" :message="error" />
          </div>
        </tabs-content>
      </tabs-root>
    </form>
    <template #footer>
      <ui-button :label="$t('top-bar.cancel')" @click="open = false" />
      <ui-button
        type="submit"
        form="preferences-form"
        :label="$t('top-bar.save')"
        variant="solid"
        tone="primary"
        :loading="saving"
        :disabled="paletteDraft !== null"
      />
    </template>
  </ui-dialog>
</template>
