<!--
  Window of the preferences, the settings saved on the server, in sections
  chosen in a list on the left (Reka UI's vertical `Tabs`: arrow keys, state
  read by screen readers). The user's profile has its own window
  (`ProfileDialog`).

  - Langue: French only for now, the interface staying in French until it is
    made multilingual (see `docs/QUESTIONS.md`); the planned languages are
    listed, inactive, and the choice is not saved yet.
  - Requêtes: the default row limit (shared with the choice in each SQL
    cell); under "Dates et heures", the time zone of the sessions of the
    engines that keep one per session (DuckDB), a name of the IANA database
    offered from those the browser knows, empty for that of the system, and
    the text of a timestamp with time zone, in that zone or in UTC
    (`docs/ROADMAP-DUCKDB.md`, decision 41).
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
  - Console: the retention of the history and of the debug log, in days.
  - Bases distantes: the reading of the databases on a web server, the
    timeouts of the connection and of a download, the largest file, and the
    days after which an unused copy leaves the cache.

  Each setting is a row, its description in sight under its name
  (`UiSettingRow`). One save for the whole window. Window, fields and buttons of Prisme (`ui/`).
-->
<script setup lang="ts">
import { Code, Database, Globe, Grid2x2, Languages, ShieldCheck, SquareTerminal } from '@lucide/vue'
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'
import { type Component, computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { errorMessage } from '@/api/errorMessage'
import type { QualifiedKind } from '@/api/generated/QualifiedKind'
import type { ZonedText } from '@/api/generated/ZonedText'
import type { WriteKind } from '@/api/generated/WriteKind'
import { WRITE_KIND_STATEMENTS } from '@/api/writeKinds'
import { LANGUAGES } from '@/i18n'
import { DEFAULT_SAVE_DELAY_MS, useSettingsStore } from '@/stores/settings'

import PreferencesQualifiedNames from './PreferencesQualifiedNames.vue'
import PreferencesWrites from './PreferencesWrites.vue'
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
const { t } = useI18n()

/**
 * Sections of the window.
 */
type Section = 'language' | 'queries' | 'writes' | 'editor' | 'pivot' | 'console' | 'remote'

/**
 * Sections in the list, with their name, icon and description.
 */
const SECTIONS: { value: Section; label: string; icon: Component; description: string }[] = [
  {
    value: 'language',
    label: 'Langue',
    icon: Languages,
    description: 'La langue des menus, des boutons et des messages.',
  },
  {
    value: 'queries',
    label: 'Requêtes',
    icon: Database,
    description: 'Combien de lignes une requête affiche, et l’heure de ses horodatages.',
  },
  {
    value: 'writes',
    label: 'Protections',
    icon: ShieldCheck,
    description:
      'Les garde-fous contre une modification par mégarde : ce que les requêtes ont le droit de modifier, et comment.',
  },
  {
    value: 'editor',
    label: 'Éditeur SQL',
    icon: Code,
    description: 'La mise en forme du texte des requêtes.',
  },
  {
    value: 'pivot',
    label: 'Pivoteur',
    icon: Grid2x2,
    description: 'Le calcul des tableaux croisés.',
  },
  {
    value: 'console',
    label: 'Console',
    icon: SquareTerminal,
    description: 'Combien de temps la console garde ce qu’elle affiche.',
  },
  {
    value: 'remote',
    label: 'Bases distantes',
    icon: Globe,
    description: 'Comment Prisme lit les bases sur un serveur web (http, https).',
  },
]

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
const CONCAT_MAX = 1_048_576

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
 * mebibytes, days of an unused copy in the cache. The server checks the same
 * bounds.
 */
const REMOTE = {
  connect: { default: 10, min: 1, max: 300 },
  download: { default: 5, min: 1, max: 1_440 },
  size: { default: 1_024, min: 1, max: 102_400 },
  cache: { default: 30, min: 1, max: 3_650 },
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
const ZONED_TEXT_ITEMS: { label: string; value: ZonedText }[] = [
  { label: 'Fuseau de la session', value: 'session' },
  { label: 'UTC', value: 'utc' },
]

/**
 * Number of kinds of write, for the count of those allowed.
 */
const WRITE_KIND_COUNT = Object.keys(WRITE_KIND_STATEMENTS).length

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
  remote_max_mebibytes: REMOTE.size.default,
  remote_cache_days: REMOTE.cache.default,
  time_zone: '',
  zoned_text: 'session' as ZonedText,
})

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
    label: `${value.toLocaleString('fr-FR')} lignes`,
    value,
  })),
)

/**
 * What the writes allowed do, under their name: nothing while the sessions
 * are read-only, else how many there are.
 */
const writesDescription = computed(() => {
  if (form.read_only_session) {
    return 'Sans effet tant que les sessions sont en lecture seule, sauf ATTACH / DETACH : la base les refuserait.'
  }
  const count = form.allowed_writes.length
  return count === 0
    ? 'Aucune : Prisme refuse toute écriture.'
    : `${count} sur ${WRITE_KIND_COUNT}. Prisme refuse celles qui ne sont pas cochées.`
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
  try {
    await settings.load()
  } catch (failure) {
    error.value = errorMessage(failure)
    return
  }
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
  form.remote_max_mebibytes = settings.settings?.remote_max_mebibytes ?? REMOTE.size.default
  form.remote_cache_days = settings.settings?.remote_cache_days ?? REMOTE.cache.default
  form.time_zone = settings.settings?.time_zone ?? ''
  const saved = settings.settings?.language ?? ''
  language.value = LANGUAGES.some((item) => item.code === saved) ? saved : AUTOMATIC_LANGUAGE
  form.zoned_text = settings.settings?.zoned_text ?? 'session'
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
    open.value = false
  } catch (failure) {
    error.value = errorMessage(failure)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <ui-dialog v-model:open="open" title="Préférences" wide>
    <form id="preferences-form" class="flex min-h-0 flex-1" @submit.prevent="save">
      <tabs-root v-model="section" orientation="vertical" class="flex min-h-0 flex-1">
        <tabs-list
          class="flex w-60 shrink-0 flex-col gap-1 border-e border-line bg-surface-sunken p-3"
          aria-label="Sections des préférences"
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
          class="flex min-h-0 min-w-0 flex-1 flex-col gap-6 overflow-y-auto px-8 py-6"
        >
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
            <ui-setting-list title="Résultats">
              <ui-setting-row
                label="Limite de lignes par défaut"
                description="Une requête sans LIMIT s’arrête là, et le résultat se signale comme tronqué. Chaque cellule SQL peut changer cette limite."
                for="preferences-row-limit"
              >
                <ui-select
                  id="preferences-row-limit"
                  v-model="form.row_limit"
                  :items="rowLimitItems"
                  label="Limite de lignes par défaut"
                  class="w-53"
                />
              </ui-setting-row>
            </ui-setting-list>
            <ui-setting-list title="Dates et heures">
              <ui-setting-row
                label="Fuseau horaire des sessions"
                description="Fuseau des sessions de DuckDB, qui en gardent un par session : un nom comme Europe/Paris ou UTC. Vide, celui du système. Un changement vaut pour les sessions ouvertes ensuite."
                for="preferences-time-zone"
              >
                <ui-input
                  id="preferences-time-zone"
                  v-model="form.time_zone"
                  :maxlength="TIME_ZONE_MAX"
                  placeholder="système"
                  list="preferences-time-zones"
                  spellcheck="false"
                  class="w-53"
                />
                <datalist id="preferences-time-zones">
                  <option v-for="zone in TIME_ZONES" :key="zone" :value="zone" />
                </datalist>
              </ui-setting-row>
              <ui-setting-row
                label="Horodatages avec fuseau"
                description="Texte d’un TIMESTAMPTZ dans les résultats et les exports : dans le fuseau de la session, comme l’écrit CAST (… AS VARCHAR), ou en UTC."
                for="preferences-zoned-text"
              >
                <ui-select
                  id="preferences-zoned-text"
                  v-model="form.zoned_text"
                  :items="ZONED_TEXT_ITEMS"
                  label="Horodatages avec fuseau"
                  class="w-53"
                />
              </ui-setting-row>
            </ui-setting-list>
          </template>

          <template v-else-if="item.value === 'writes'">
            <ui-setting-list>
              <ui-setting-row
                label="Sessions en lecture seule"
                description="La base refuse toute écriture, en plus du contrôle de Prisme ; seuls ATTACH et DETACH restent possibles, la base attachée étant elle aussi en lecture seule. Désactivez-la pour autoriser les écritures cochées ci-dessous."
                for="preferences-read-only"
              >
                <ui-switch id="preferences-read-only" v-model="form.read_only_session" />
              </ui-setting-row>
              <ui-setting-row
                label="Nom de base obligatoire"
                description="Prisme refuse un DROP ou un TRUNCATE dont l’objet est nommé sans sa base (ma_base.ma_table) : la base courante de la session le résoudrait sans qu’on s’en aperçoive. Décochez une instruction pour l’accepter sans nom de base. Les tables temporaires n’en ont pas besoin."
                stacked
              >
                <preferences-qualified-names v-model="form.qualified_names" />
              </ui-setting-row>
              <ui-setting-row label="Écritures autorisées" :description="writesDescription" stacked>
                <preferences-writes
                  v-model="form.allowed_writes"
                  :read-only="form.read_only_session"
                />
              </ui-setting-row>
            </ui-setting-list>
          </template>

          <ui-setting-list v-else-if="item.value === 'editor'">
            <ui-setting-row
              label="Indentation"
              description="Un niveau d’indentation, avec Tab et Maj-Tab dans l’éditeur et pour Enjoliver. De 1 à 8 espaces."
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
              <span class="w-18 text-fg-secondary">espaces</span>
            </ui-setting-row>
            <ui-setting-row
              label="Enregistrement du texte"
              description="Délai entre la dernière modification du texte et son enregistrement. De 0,1 à 10 secondes."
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
              <span class="w-18 text-fg-secondary">secondes</span>
            </ui-setting-row>
            <ui-setting-row
              label="Taille du texte"
              description="Un texte plus grand n’est pas enregistré. Un texte de plus de 64 Mo ne peut pas être exécuté. De 1 à 50 Mo."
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
              <span class="w-18 text-fg-secondary">Mo</span>
            </ui-setting-row>
            <ui-setting-row
              label="Purge des éditeurs fermés"
              description="Un éditeur fermé reste rouvrable pendant ce temps, puis il est supprimé avec ses résultats. De 1 à 3 650 jours."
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
              <span class="w-18 text-fg-secondary">jours</span>
            </ui-setting-row>
          </ui-setting-list>

          <ui-setting-list v-else-if="item.value === 'pivot'">
            <ui-setting-row
              label="Longueur d’un GROUP_CONCAT"
              description="Au-delà, le Pivoteur garde les valeurs entières qui tiennent, suivies de « … » et du nombre de valeurs omises. De 100 octets à 1 Mio."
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
              <span class="w-18 text-fg-secondary">octets</span>
            </ui-setting-row>
            <ui-setting-row
              label="Mise à jour pendant la réception"
              description="Pendant que les lignes arrivent, délai le plus court entre deux calculs du tableau. De 0,2 à 60 secondes."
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
              <span class="w-18 text-fg-secondary">secondes</span>
            </ui-setting-row>
          </ui-setting-list>

          <ui-setting-list v-else-if="item.value === 'console'">
            <ui-setting-row
              label="Historique des requêtes"
              description="Les requêtes exécutées restent dans la console pendant ce temps. De 1 à 3 650 jours."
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
              <span class="w-18 text-fg-secondary">jours</span>
            </ui-setting-row>
            <ui-setting-row
              label="Messages de débogage"
              description="Les messages de débogage restent dans la console pendant ce temps. De 1 à 3 650 jours."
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
              <span class="w-18 text-fg-secondary">jours</span>
            </ui-setting-row>
          </ui-setting-list>

          <ui-setting-list v-else-if="item.value === 'remote'">
            <ui-setting-row
              label="Délai de connexion"
              description="Attente la plus longue de la connexion au serveur web. De 1 à 300 secondes."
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
              <span class="w-18 text-fg-secondary">secondes</span>
            </ui-setting-row>
            <ui-setting-row
              label="Durée d’un téléchargement"
              description="Au-delà, le téléchargement d’une base s’arrête. De 1 à 1 440 minutes."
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
              <span class="w-18 text-fg-secondary">minutes</span>
            </ui-setting-row>
            <ui-setting-row
              label="Taille la plus grande"
              description="Une base plus grande n’est pas téléchargée. De 1 Mio à 100 Gio."
              for="preferences-remote-size"
            >
              <ui-input
                id="preferences-remote-size"
                v-model="form.remote_max_mebibytes"
                type="number"
                :min="REMOTE.size.min"
                :max="REMOTE.size.max"
                required
                class="w-27"
              />
              <span class="w-18 text-fg-secondary">Mio</span>
            </ui-setting-row>
            <ui-setting-row
              label="Copies inutilisées"
              description="Prisme garde une copie de chaque base distante, et la supprime quand aucune session ne l’a ouverte pendant ce temps. De 1 à 3 650 jours."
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
              <span class="w-18 text-fg-secondary">jours</span>
            </ui-setting-row>
          </ui-setting-list>
          <ui-message v-if="error" tone="error" :message="error" />
        </tabs-content>
      </tabs-root>
    </form>
    <template #footer>
      <ui-button label="Annuler" @click="open = false" />
      <ui-button
        type="submit"
        form="preferences-form"
        label="Enregistrer"
        variant="solid"
        tone="primary"
        :loading="saving"
      />
    </template>
  </ui-dialog>
</template>
