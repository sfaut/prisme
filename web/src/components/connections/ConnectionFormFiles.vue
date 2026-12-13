<!--
  Settings of a source held in files, on a single page, in lists of
  settings by subject: Général (name), Base principale (its origin and its
  location), Bases attachées (up to the most its engine attaches), Session
  (queries run on connection, keep-alive delay, statistics where the engine
  has them), Navigateur (system schemas). Shown by the connections manager
  for a saved connection and for the settings step of a creation. The rules
  of the databases come from the capabilities of the engine (`FilesRules`,
  `GET /api/engines`), the texts that name its own statements from the
  kind of source of the engine (`ENGINE_TYPES`, `ConnectionTexts`).

  The main database (named by its engine) comes from an existing file, a new file
  created empty when the connection is saved, or memory: empty at each
  session, lost when it closes. Each attached database has its alias, its
  origin and its location; every one attaches at each opening of a session.
  Accès aux fichiers (the switch of the allowed folders and their list)
  limits the statements that reach files to those folders and to the files
  of the databases; the engine says which statements in its texts
  (`ConnectionTexts.filesAccess`).
  A remote database of the saved connection, its location unchanged, has
  "Importer…" (`importable`), which emits `import`: the manager asks for a
  local file, which becomes its location (`docs/ROADMAP-DUCKDB.md`, decision
  35).
  An attached database of the saved connection that is removed stays struck
  through, its file left on the disk, and "Rétablir" brings it back until
  saving; one added since goes at once.
  A location is an absolute path on the machine of Prisme's server, or the
  address of a remote file (`https`), copied and read only: the pill beside
  the field shows the protocol read from the typing. The field of the
  queries run on connection states the settings of the connection they may
  change (the pragmas of SQLite), as the engine lists them
  (`Capabilities.session_settings`, `GET /api/engines`).

  The maximum lengths repeat the server's (`connectionForm.ts`); the other
  checks (schemas, locations, files to create) are made by the server,
  whose message the manager shows.
-->
<script setup lang="ts">
import {
  HardDriveDownload,
  FileCheck,
  FilePlus,
  FolderPlus,
  MemoryStick,
  Plus,
  TriangleAlert,
  Trash2,
  Undo2,
} from '@lucide/vue'
import { RadioGroupItem, RadioGroupRoot } from 'reka-ui'
import { type Component, computed, onMounted, ref, useId } from 'vue'

import { fetchEngines } from '@/api/engines'
import { filesRulesOf } from '@/api/filesRules'
import type { EngineInfo } from '@/api/generated/EngineInfo'

import {
  type ConnectionForm,
  type DatabaseInput,
  type DatabaseOrigin,
  LENGTHS,
  SESSION_TIMEOUT_MAX,
  schemeOf,
} from './connectionForm'
import { ENGINE_TYPES } from './sourceTypes'

import ConnectionSchemeBadge from './ConnectionSchemeBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'
import UiTextarea from '@/components/ui/UiTextarea.vue'

/**
 * Input, changed in place.
 */
const form = defineModel<ConnectionForm>('form', { required: true })

const props = withDefaults(
  defineProps<{
    /**
     * Positions of the remote databases of the saved connection, their
     * location unchanged, that can be imported into a local file.
     */
    importable?: number[]
    /**
     * Position of the database being imported, `null` if none.
     */
    importing?: number | null
  }>(),
  { importable: () => [], importing: null },
)

const emit = defineEmits<{
  /**
   * The user asks to import the database at `position` into a local file.
   */
  import: [position: number]
}>()

/**
 * Prefix of the ids of the fields, that their names label.
 */
const id = useId()

/**
 * Origins of a database, in the order offered, with what each one means.
 */
const ORIGINS: {
  value: DatabaseOrigin
  label: string
  short: string
  description: string
  icon: Component
}[] = [
  {
    value: 'existing',
    label: 'Fichier existant',
    short: 'Existant',
    description: 'Ouvert tel quel ; une adresse https est copiée et lue seulement.',
    icon: FileCheck,
  },
  {
    value: 'new',
    label: 'Nouveau fichier',
    short: 'À créer',
    description: 'Créé vide à l’enregistrement ; refusé s’il existe déjà.',
    icon: FilePlus,
  },
  {
    value: 'memory',
    label: 'En mémoire',
    short: 'En mémoire',
    description: 'Vide à chaque session, perdue à sa fermeture.',
    icon: MemoryStick,
  },
]

/**
 * Origins offered for an attached database, under their short label: the
 * row of the database leaves the room to its location.
 */
const ATTACHED_ORIGINS = ORIGINS.map(({ value, short, icon }) => ({ value, label: short, icon }))

/**
 * Description of the location of a database, by its origin.
 */
const LOCATION_DESCRIPTIONS: Record<Exclude<DatabaseOrigin, 'memory'>, string> = {
  existing: 'Chemin absolu sur la machine du serveur de Prisme, ou adresse https.',
  new: 'Chemin absolu du fichier à créer, sur la machine du serveur de Prisme.',
}

/**
 * Engines of Prisme, `null` until read: the field of the queries run on
 * connection then names no setting, and no database can be attached yet.
 */
const engines = ref<EngineInfo[] | null>(null)

onMounted(async () => {
  try {
    engines.value = await fetchEngines()
  } catch {
    // Server unreachable: the field names no setting.
  }
})

/**
 * Rules of the databases of the engine, `null` until read.
 */
const rules = computed(() => filesRulesOf(engines.value, form.value.engine))

/**
 * Databases the engine attaches to the main one at most, none until read,
 * `null` for an engine without limit.
 */
const attachedMax = computed(() => (rules.value === null ? 0 : rules.value.attached_max))

/**
 * Can one more database be attached, `kept` being attached?
 */
function roomFor(kept: number): boolean {
  return attachedMax.value === null || kept < attachedMax.value
}

/**
 * Texts of the form that name the statements of the engine.
 */
const texts = computed(() => ENGINE_TYPES[form.value.engine].connection)

/**
 * Description of the field of the queries run on connection: the settings
 * of the connection its engine lets them change.
 */
const initDescription = computed(() => {
  const settings =
    engines.value?.find((info) => info.engine === form.value.engine)?.capabilities
      .session_settings ?? []
  const base = texts.value.initDescription
  return settings.length === 0
    ? base
    : `${base} Seuls ceux-ci sont permis : ${settings.join(', ')}.`
})

/**
 * Main database: always the first.
 */
const main = computed(() => form.value.databases[0]!)

/**
 * Databases attached to the main one, in their order.
 */
const attached = computed(() => form.value.databases.slice(1))

/**
 * Number of the databases attached, those removed left out.
 */
const kept = computed(() => attached.value.filter((database) => !database.removed).length)

/**
 * Adds an attached database, to open from an existing file.
 */
function attach(): void {
  form.value.databases.push({
    alias: '',
    origin: 'existing',
    location: '',
    saved: false,
    removed: false,
  })
}

/**
 * Removes an attached database: struck through if it comes from the saved
 * connection, dropped from the input otherwise.
 *
 * @param index Rank of the database among the attached ones.
 */
function remove(index: number): void {
  const database = form.value.databases[index + 1]!
  if (database.saved) {
    database.removed = true
  } else {
    form.value.databases.splice(index + 1, 1)
  }
}

/**
 * Protocol of a database as typed: `memory` in memory, else that of its
 * location.
 *
 * @param database Input of the database.
 */
function schemeOfInput(database: DatabaseInput): string | null {
  return database.origin === 'memory' ? 'memory' : schemeOf(database.location)
}

/**
 * What the removal of a database does: its file stays on the disk, its
 * content in memory goes with the sessions.
 *
 * @param database Input of the database removed.
 */
function removedText(database: DatabaseInput): string {
  const scheme = schemeOfInput(database)
  return scheme === 'memory'
    ? 'Retirée à l’enregistrement, avec son contenu en mémoire.'
    : scheme === 'file'
      ? 'Retirée à l’enregistrement ; le fichier reste sur le disque.'
      : 'Retirée à l’enregistrement.'
}

/**
 * Adds an allowed folder, empty.
 */
function addFolder(): void {
  form.value.allowed_folders.push('')
}

/**
 * Changes the allowed folder at `index`.
 *
 * @param index Rank of the folder.
 * @param value Folder typed.
 */
function setFolder(index: number, value: string | number): void {
  form.value.allowed_folders[index] = String(value)
}

/**
 * Removes the allowed folder at `index`.
 *
 * @param index Rank of the folder.
 */
function removeFolder(index: number): void {
  form.value.allowed_folders.splice(index, 1)
}

/**
 * Brings back an attached database removed.
 *
 * @param index Rank of the database among the attached ones.
 */
function restore(index: number): void {
  form.value.databases[index + 1]!.removed = false
}
</script>

<template>
  <ui-setting-list title="Général">
    <ui-setting-row
      label="Nom"
      description="Nom de la source dans le navigateur et les éditeurs."
      :for="`${id}-name`"
    >
      <ui-input
        :id="`${id}-name`"
        v-model="form.name"
        :maxlength="LENGTHS.name"
        placeholder="ventes, inventaire…"
        class="w-60"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list title="Base principale">
    <ui-setting-row label="Origine" description="Où se crée une table écrite sans schéma." stacked>
      <radio-group-root
        v-model="main.origin"
        orientation="horizontal"
        aria-label="Origine de la base principale"
        class="grid grid-cols-3 gap-3"
      >
        <radio-group-item
          v-for="origin in ORIGINS"
          :key="origin.value"
          :value="origin.value"
          class="flex cursor-pointer items-start gap-3 rounded-control border border-line bg-surface p-3 text-start data-[state=checked]:border-primary data-[state=checked]:bg-primary/10 data-[state=unchecked]:hover:bg-surface-raised"
        >
          <component :is="origin.icon" class="size-5 shrink-0 text-primary" aria-hidden="true" />
          <span class="flex min-w-0 flex-col gap-1">
            <span class="font-medium text-fg-strong">{{ origin.label }}</span>
            <span class="text-sm text-fg-secondary">{{ origin.description }}</span>
          </span>
        </radio-group-item>
      </radio-group-root>
    </ui-setting-row>
    <ui-setting-row
      v-if="main.origin !== 'memory'"
      label="Emplacement"
      :description="LOCATION_DESCRIPTIONS[main.origin]"
      :for="`${id}-main`"
      stacked
    >
      <div class="flex w-full items-center gap-2">
        <ui-input
          :id="`${id}-main`"
          v-model="main.location"
          :maxlength="LENGTHS.location"
          :placeholder="texts.locationPlaceholder ?? ''"
          spellcheck="false"
          class="min-w-0 flex-1"
        />
        <connection-scheme-badge
          v-if="schemeOf(main.location)"
          :scheme="schemeOf(main.location)!"
        />
        <ui-button
          v-if="props.importable.includes(0)"
          :icon="HardDriveDownload"
          label="Importer…"
          small
          :loading="props.importing === 0"
          :disabled="props.importing !== null"
          @click="emit('import', 0)"
        />
      </div>
    </ui-setting-row>
  </ui-setting-list>

  <div class="flex flex-col gap-3">
    <ui-setting-list title="Bases attachées">
      <p v-if="attached.length === 0" class="px-4 py-3 text-sm text-fg-secondary">
        Aucune. Une base attachée se lit sous son schéma, comme
        <code class="font-mono">archive.clients</code>.
      </p>
      <template v-for="(database, index) in attached" :key="index">
        <div v-if="database.removed" class="flex items-center gap-3 px-4 py-3">
          <div class="flex min-w-0 flex-1 flex-col gap-1">
            <div class="flex min-w-0 items-center gap-2 text-fg-secondary">
              <span class="font-mono line-through text-trim">{{ database.alias }}</span>
              <connection-scheme-badge
                v-if="schemeOfInput(database)"
                :scheme="schemeOfInput(database)!"
              />
              <span
                v-if="database.origin !== 'memory'"
                class="min-w-0 truncate font-mono text-sm line-through text-trim"
              >
                {{ database.location }}
              </span>
            </div>
            <p class="text-sm text-fg-secondary">{{ removedText(database) }}</p>
          </div>
          <ui-button
            :icon="Undo2"
            label="Rétablir"
            small
            :disabled="!roomFor(kept)"
            @click="restore(index)"
          />
        </div>
        <div v-else class="flex items-center gap-3 px-4 py-3">
          <ui-input
            v-model="database.alias"
            :maxlength="LENGTHS.alias"
            placeholder="schéma"
            spellcheck="false"
            :aria-label="`Schéma de la base attachée ${index + 1}`"
            class="w-36"
          />
          <ui-select
            v-model="database.origin"
            :items="ATTACHED_ORIGINS"
            :label="`Origine de la base attachée ${index + 1}`"
            class="w-48"
          />
          <ui-input
            v-if="database.origin !== 'memory'"
            v-model="database.location"
            :maxlength="LENGTHS.location"
            :placeholder="database.origin === 'new' ? 'fichier à créer' : 'chemin ou adresse https'"
            spellcheck="false"
            :aria-label="`Emplacement de la base attachée ${index + 1}`"
            class="min-w-0 flex-1"
          />
          <span v-else class="flex min-w-0 flex-1 items-center gap-2 text-sm text-fg-secondary">
            <connection-scheme-badge scheme="memory" />
            <span class="text-trim">vide à chaque session</span>
          </span>
          <connection-scheme-badge
            v-if="database.origin !== 'memory' && schemeOf(database.location)"
            :scheme="schemeOf(database.location)!"
          />
          <ui-button
            v-if="props.importable.includes(index + 1)"
            :icon="HardDriveDownload"
            label="Importer…"
            small
            :loading="props.importing === index + 1"
            :disabled="props.importing !== null"
            @click="emit('import', index + 1)"
          />
          <ui-button
            :icon="Trash2"
            variant="ghost"
            :aria-label="`Retirer la base attachée ${database.alias || index + 1}`"
            @click="remove(index)"
          />
        </div>
      </template>
    </ui-setting-list>
    <div class="flex items-center gap-3">
      <ui-button
        :icon="Plus"
        label="Attacher une base"
        :disabled="!roomFor(kept)"
        @click="attach"
      />
      <span class="text-sm text-fg-secondary">
        Chacune s’attache à chaque session<template v-if="attachedMax !== null">
          ; {{ attachedMax }} au plus</template
        >.
      </span>
    </div>
  </div>

  <div v-if="texts.filesAccess" class="flex flex-col gap-3">
    <ui-setting-list title="Accès aux fichiers">
      <ui-setting-row
        label="Dossiers autorisés"
        :description="texts.filesAccess"
        :for="`${id}-allowed`"
      >
        <ui-switch :id="`${id}-allowed`" v-model="form.allowed_folders_only" />
      </ui-setting-row>
      <template v-if="form.allowed_folders_only">
        <p v-if="form.allowed_folders.length === 0" class="px-4 py-3 text-sm text-fg-secondary">
          Aucun dossier : les requêtes n’atteignent que les bases de la connexion.
        </p>
        <div
          v-for="(folder, index) in form.allowed_folders"
          :key="index"
          class="flex items-center gap-3 px-4 py-3"
        >
          <ui-input
            :model-value="folder"
            :maxlength="LENGTHS.folder"
            placeholder="D:\data\imports"
            spellcheck="false"
            :aria-label="`Dossier autorisé ${index + 1}`"
            class="min-w-0 flex-1"
            @update:model-value="(value) => setFolder(index, value)"
          />
          <ui-button
            :icon="Trash2"
            variant="ghost"
            :aria-label="`Retirer le dossier autorisé ${index + 1}`"
            @click="removeFolder(index)"
          />
        </div>
      </template>
      <p v-else class="flex items-center gap-3 px-4 py-3 text-sm text-fg-secondary">
        <triangle-alert class="size-5 shrink-0 text-warning" aria-hidden="true" />
        Les requêtes atteignent tout fichier que le serveur de Prisme peut lire.
      </p>
    </ui-setting-list>
    <div v-if="form.allowed_folders_only" class="flex items-center gap-3">
      <ui-button :icon="FolderPlus" label="Ajouter un dossier" @click="addFolder" />
      <span class="text-sm text-fg-secondary">
        Chemin absolu sur la machine du serveur de Prisme, sous-dossiers compris.
      </span>
    </div>
  </div>

  <ui-setting-list title="Session">
    <ui-setting-row
      label="À la connexion"
      :description="initDescription"
      :for="`${id}-init`"
      stacked
    >
      <ui-textarea
        :id="`${id}-init`"
        v-model="form.init_sql"
        :maxlength="LENGTHS.initSql"
        rows="3"
        :placeholder="texts.initPlaceholder"
        class="w-full"
      />
    </ui-setting-row>
    <ui-setting-row
      label="Session gardée"
      description="La session (connexion, transactions, requêtes en cours, bases en mémoire) reste ouverte ce temps après la fermeture de la page, qui s’y raccroche à son retour ; 0 la ferme aussitôt."
      :for="`${id}-timeout`"
    >
      <ui-input
        :id="`${id}-timeout`"
        v-model="form.session_timeout_minutes"
        type="number"
        :min="0"
        :max="SESSION_TIMEOUT_MAX"
        required
        class="w-27"
      />
      <span class="text-fg-secondary">min</span>
    </ui-setting-row>
    <ui-setting-row
      v-if="rules?.statistics && texts.statistics"
      label="Mettre à jour les statistiques"
      :description="texts.statistics"
      :for="`${id}-optimize`"
    >
      <ui-switch :id="`${id}-optimize`" v-model="form.optimize" />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list title="Navigateur">
    <ui-setting-row
      label="Afficher le schéma système"
      :description="texts.systemNamespaces"
      :for="`${id}-system`"
    >
      <ui-switch :id="`${id}-system`" v-model="form.show_system_schemas" />
    </ui-setting-row>
  </ui-setting-list>
</template>
