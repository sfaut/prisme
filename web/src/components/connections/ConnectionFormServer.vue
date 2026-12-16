<!--
  Settings of a server connection (MySQL / MariaDB, PostgreSQL), on a single
  page, in lists of settings by subject: Général (name), Accès (connection
  URL, host, port, account, password, database), Chiffrement (TLS mode, and the certificates of the authorities
  when the mode checks the server), Session (queries run on connection,
  keep-alive delay),
  Navigateur (system databases). Each setting says what it changes under its
  name. Shown by the connections manager for a saved connection and for the
  settings step of a creation.

  The interface does not know the saved password: the field starts empty,
  and its description says what an empty field means (`password`): kept for
  a saved connection, that of the copied connection for a copy.

  "À la connexion" receives queries run when each connection to the database
  opens, separated by ";": only session settings (`SET NAMES`,
  `SET SESSION sql_mode`...) are allowed, the server refuses the rest on
  saving.

  A connection URL pasted, or typed then confirmed by Enter, fills the fields
  of access and the TLS mode with its parts, as the server reads them
  (`POST /api/connections/url`): a banner under it names the parameters that
  the settings cannot hold, or why it was not read. The URL itself is kept
  by the page only, until the form closes; a URL of another engine than the
  one of the form fills nothing.

  The maximum lengths repeat the server's (`connectionForm.ts`); the other
  checks are made by the server, whose message the manager shows.
-->
<script setup lang="ts">
import { Eye, EyeOff } from '@lucide/vue'
import { computed, nextTick, ref, useId } from 'vue'

import { readConnectionUrl } from '@/api/connections'
import { errorMessage } from '@/api/errorMessage'
import type { TlsMode } from '@/api/generated/TlsMode'

import { type ConnectionForm, LENGTHS, SESSION_TIMEOUT_MAX } from './connectionForm'
import { ENGINE_TYPES } from './sourceTypes'

import UiMessage from '@/components/ui/UiMessage.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'
import UiTextarea from '@/components/ui/UiTextarea.vue'
import { type Message } from '@/api/messages'

/**
 * TLS modes, from the weakest to the strictest, each with its label and what
 * it does.
 */
const TLS_MODES: { value: TlsMode; label: string; description: string }[] = [
  {
    value: 'disable',
    label: 'Désactivé',
    description: 'Les échanges passent en clair sur le réseau.',
  },
  {
    value: 'prefer',
    label: 'Si le serveur l’offre',
    description:
      'Chiffré quand le serveur offre TLS, en clair sinon ; son certificat n’est pas vérifié.',
  },
  {
    value: 'require',
    label: 'Exigé',
    description: 'Toujours chiffré ; le certificat du serveur n’est pas vérifié.',
  },
  {
    value: 'verify_ca',
    label: 'Autorité vérifiée',
    description:
      'Toujours chiffré ; le certificat du serveur doit être signé par une autorité de confiance.',
  },
  {
    value: 'verify_full',
    label: 'Autorité et nom vérifiés',
    description:
      'Toujours chiffré ; le certificat du serveur doit être signé par une autorité de confiance et établi pour le nom de l’hôte.',
  },
]

const props = defineProps<{
  /**
   * Meaning of an empty password: none yet (`new`), the saved one (`saved`),
   * that of the copied connection (`copy`).
   */
  password: 'new' | 'saved' | 'copy'
}>()

/**
 * Input, changed in place.
 */
const form = defineModel<ConnectionForm>('form', { required: true })

/**
 * Prefix of the ids of the fields, that their names label.
 */
const id = useId()

/**
 * Is the password shown in clear?
 */
const showPassword = ref(false)

/**
 * Texts of the form that name the statements of the engine.
 */
const texts = computed(() => ENGINE_TYPES[form.value.engine].connection)

/**
 * The TLS mode chosen, with what it does.
 */
const tlsMode = computed(() => TLS_MODES.find((mode) => mode.value === form.value.tls_mode))

/**
 * Does the mode check the certificate of the server, against the
 * authorities of the connection?
 */
const verifies = computed(
  () => form.value.tls_mode === 'verify_ca' || form.value.tls_mode === 'verify_full',
)

/**
 * Connection URL typed or pasted, kept by the page alone.
 */
const url = ref('')

/**
 * Outcome of the last reading of the URL, shown under it; `null` before
 * any, or once closed.
 */
const urlNotice = ref<{ tone: 'info' | 'error'; title: Message | string } | null>(null)

/**
 * Reads the connection URL, then fills the fields of access and the TLS
 * mode with its parts. A URL without a host names the server of the
 * machine, as libpq and the MySQL clients read it.
 */
async function readUrl(): Promise<void> {
  const text = url.value.trim()
  if (text === '') {
    urlNotice.value = null
    return
  }
  try {
    const fields = await readConnectionUrl(text)
    if (fields.engine !== form.value.engine) {
      urlNotice.value = {
        tone: 'error',
        title: `URL d’un serveur ${ENGINE_TYPES[fields.engine].label} : cette connexion est de type ${ENGINE_TYPES[form.value.engine].label}.`,
      }
      return
    }
    Object.assign(form.value, {
      host: fields.host === '' ? 'localhost' : fields.host,
      port: fields.port,
      username: fields.username,
      password: fields.password,
      database_name: fields.database_name,
      tls_mode: fields.tls_mode,
    })
    urlNotice.value = {
      tone: 'info',
      title:
        fields.ignored.length === 0
          ? 'Champs remplis depuis l’URL.'
          : `Champs remplis depuis l’URL. Non repris : ${fields.ignored.join(', ')} ; le SQL à la connexion peut les poser.`,
    }
  } catch (failure) {
    urlNotice.value = { tone: 'error', title: errorMessage(failure) }
  }
}

/**
 * Reads the URL pasted, once the field holds it.
 */
async function readPasted(): Promise<void> {
  await nextTick()
  await readUrl()
}

/**
 * Description of the password, by the meaning of an empty field.
 */
const passwordDescription = computed(
  () =>
    ({
      new: 'Chiffré dans la base de Prisme, jamais renvoyé au navigateur.',
      saved: 'Laissé vide, il reste inchangé.',
      copy: 'Laissé vide, il reprend celui de la connexion copiée.',
    })[props.password],
)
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
        placeholder="prod, local…"
        class="w-60"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list title="Accès">
    <ui-setting-row
      label="URL de connexion"
      description="Collée ici, elle remplit les champs ci-dessous ; elle-même n’est pas gardée."
      :for="`${id}-url`"
      stacked
    >
      <div class="flex flex-col gap-3">
        <ui-input
          :id="`${id}-url`"
          v-model="url"
          :placeholder="texts.urlPlaceholder ?? ''"
          spellcheck="false"
          autocomplete="off"
          class="w-full font-mono"
          @paste="readPasted"
          @keydown.enter.prevent="readUrl"
        />
        <ui-message
          v-if="urlNotice"
          :tone="urlNotice.tone"
          :message="urlNotice.title"
          small
          @close="urlNotice = null"
        />
      </div>
    </ui-setting-row>
    <ui-setting-row label="Hôte" description="Nom ou adresse du serveur." :for="`${id}-host`">
      <ui-input :id="`${id}-host`" v-model="form.host" :maxlength="LENGTHS.host" class="w-60" />
    </ui-setting-row>
    <ui-setting-row label="Port" description="De 1 à 65 535." :for="`${id}-port`">
      <ui-input
        :id="`${id}-port`"
        v-model="form.port"
        type="number"
        :min="1"
        :max="65535"
        required
        class="w-27"
      />
    </ui-setting-row>
    <ui-setting-row
      label="Compte"
      description="Un compte en lecture seule protège des écritures."
      :for="`${id}-username`"
    >
      <ui-input
        :id="`${id}-username`"
        v-model="form.username"
        :maxlength="LENGTHS.username"
        class="w-60"
      />
    </ui-setting-row>
    <ui-setting-row label="Mot de passe" :description="passwordDescription" :for="`${id}-password`">
      <ui-input
        :id="`${id}-password`"
        v-model="form.password"
        :type="showPassword ? 'text' : 'password'"
        autocomplete="new-password"
        :placeholder="password === 'new' ? '' : 'inchangé'"
        class="w-60"
      >
        <template #trailing>
          <ui-button
            :icon="showPassword ? EyeOff : Eye"
            variant="ghost"
            small
            :aria-label="showPassword ? 'Masquer le mot de passe' : 'Afficher le mot de passe'"
            @click="showPassword = !showPassword"
          />
        </template>
      </ui-input>
    </ui-setting-row>
    <ui-setting-row label="Base" description="Base ouverte par défaut." :for="`${id}-database`">
      <ui-input
        :id="`${id}-database`"
        v-model="form.database_name"
        :maxlength="LENGTHS.databaseName"
        placeholder="facultatif"
        class="w-60"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list title="Chiffrement">
    <ui-setting-row label="TLS" :description="tlsMode?.description" :for="`${id}-tls`">
      <ui-select
        :id="`${id}-tls`"
        v-model="form.tls_mode"
        :items="TLS_MODES"
        label="TLS"
        class="w-60"
      />
    </ui-setting-row>
    <ui-setting-row
      v-if="verifies"
      label="Certificat d’autorité"
      description="Certificats PEM des autorités de confiance, celle d’un serveur interne par exemple ; laissé vide, les autorités publiques connues de Prisme."
      :for="`${id}-authority`"
      stacked
    >
      <ui-textarea
        :id="`${id}-authority`"
        v-model="form.tls_authority"
        :maxlength="LENGTHS.tlsAuthority"
        rows="4"
        spellcheck="false"
        placeholder="-----BEGIN CERTIFICATE-----"
        class="w-full font-mono"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list title="Session">
    <ui-setting-row
      label="À la connexion"
      :description="texts.initDescription"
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
      description="La session (connexion, transactions, requêtes en cours) reste ouverte ce temps après la fermeture de la page, qui s’y raccroche à son retour ; 0 la ferme aussitôt."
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
  </ui-setting-list>

  <ui-setting-list title="Navigateur">
    <ui-setting-row
      label="Afficher les bases système"
      :description="texts.systemNamespaces"
      :for="`${id}-system`"
    >
      <ui-switch :id="`${id}-system`" v-model="form.show_system_schemas" />
    </ui-setting-row>
  </ui-setting-list>
</template>
