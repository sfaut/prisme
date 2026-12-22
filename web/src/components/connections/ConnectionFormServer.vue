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
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { readConnectionUrl } from '@/api/connections'
import { serverRules } from '@/api/engines'
import { errorMessage } from '@/api/errorMessage'
import type { ServerRules } from '@/api/generated/ServerRules'
import type { TlsMode } from '@/api/generated/TlsMode'

import { type ConnectionForm, LENGTHS, SESSION_TIMEOUT_MAX, changeTlsMode } from './connectionForm'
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
const TLS_TEXTS = computed<{ value: TlsMode; label: string; description: string }[]>(() => [
  {
    value: 'disable',
    label: t('connections.tls.disable.label'),
    description: t('connections.tls.disable.description'),
  },
  {
    value: 'prefer',
    label: t('connections.tls.prefer.label'),
    description: t('connections.tls.prefer.description'),
  },
  {
    value: 'require',
    label: t('connections.tls.require.label'),
    description: t('connections.tls.require.description'),
  },
  {
    value: 'verify_ca',
    label: t('connections.tls.verify_ca.label'),
    description: t('connections.tls.verify_ca.description'),
  },
  {
    value: 'verify_full',
    label: t('connections.tls.verify_full.label'),
    description: t('connections.tls.verify_full.description'),
  },
])

const { t } = useI18n()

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
 * Rules of the server of the engine, `null` until they are read.
 */
const rules = ref<ServerRules | null>(null)
watch(
  () => form.value.engine,
  async (engine) => {
    // Without them, every mode shows, and the server refuses a wrong one.
    rules.value = await serverRules(engine).catch(() => null)
  },
  { immediate: true },
)

/**
 * The TLS modes the engine offers.
 */
const tlsModes = computed(() =>
  TLS_TEXTS.value.filter(({ value }) => rules.value?.tls_modes.includes(value) ?? true),
)

/**
 * The TLS mode chosen, with what it does.
 */
const tlsMode = computed(() => TLS_TEXTS.value.find((mode) => mode.value === form.value.tls_mode))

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
        title: t('connections.server.url_other_engine', {
          url: ENGINE_TYPES[fields.engine].label,
          connection: ENGINE_TYPES[form.value.engine].label,
        }),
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
          ? t('connections.server.url_filled')
          : t('connections.server.url_filled_ignored', { ignored: fields.ignored.join(', ') }),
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
      new: t('connections.server.password_new'),
      saved: t('connections.server.password_saved'),
      copy: t('connections.server.password_copy'),
    })[props.password],
)
</script>

<template>
  <ui-setting-list :title="$t('connections.section.general')">
    <ui-setting-row
      :label="$t('connections.field.name')"
      :description="$t('connections.field.name_description')"
      :for="`${id}-name`"
    >
      <ui-input
        :id="`${id}-name`"
        v-model="form.name"
        :maxlength="LENGTHS.name"
        :placeholder="$t('connections.server.name_placeholder')"
        class="w-60"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list :title="$t('connections.server.access')">
    <ui-setting-row
      :label="$t('connections.server.url')"
      :description="$t('connections.server.url_description')"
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
    <ui-setting-row
      :label="$t('connections.server.host')"
      :description="$t('connections.server.host_description')"
      :for="`${id}-host`"
    >
      <ui-input :id="`${id}-host`" v-model="form.host" :maxlength="LENGTHS.host" class="w-60" />
    </ui-setting-row>
    <ui-setting-row
      :label="$t('connections.server.port')"
      :description="$t('connections.server.port_description')"
      :for="`${id}-port`"
    >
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
      :label="$t('connections.server.account')"
      :description="$t('connections.server.account_description')"
      :for="`${id}-username`"
    >
      <ui-input
        :id="`${id}-username`"
        v-model="form.username"
        :maxlength="LENGTHS.username"
        class="w-60"
      />
    </ui-setting-row>
    <ui-setting-row
      :label="$t('connections.server.password')"
      :description="passwordDescription"
      :for="`${id}-password`"
    >
      <ui-input
        :id="`${id}-password`"
        v-model="form.password"
        :type="showPassword ? 'text' : 'password'"
        autocomplete="new-password"
        :placeholder="password === 'new' ? '' : $t('connections.server.unchanged')"
        class="w-60"
      >
        <template #trailing>
          <ui-button
            :icon="showPassword ? EyeOff : Eye"
            variant="ghost"
            small
            :aria-label="
              showPassword
                ? $t('connections.server.hide_password')
                : $t('connections.server.show_password')
            "
            @click="showPassword = !showPassword"
          />
        </template>
      </ui-input>
    </ui-setting-row>
    <ui-setting-row
      :label="$t('connections.server.database')"
      :description="$t('connections.server.database_description')"
      :for="`${id}-database`"
    >
      <ui-input
        :id="`${id}-database`"
        v-model="form.database_name"
        :maxlength="LENGTHS.databaseName"
        :placeholder="$t('connections.server.optional')"
        class="w-60"
      />
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list :title="$t('connections.server.encryption')">
    <ui-setting-row label="TLS" :description="tlsMode?.description" :for="`${id}-tls`">
      <ui-select
        :id="`${id}-tls`"
        :model-value="form.tls_mode"
        :items="tlsModes"
        label="TLS"
        class="w-60"
        @update:model-value="$event !== undefined && changeTlsMode(form, $event, rules)"
      />
    </ui-setting-row>
    <ui-setting-row
      v-if="verifies"
      :label="$t('connections.server.authority')"
      :description="$t('connections.server.authority_description')"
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

  <ui-setting-list :title="$t('connections.section.session')">
    <ui-setting-row
      :label="$t('connections.field.on_connect')"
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
      :label="$t('connections.field.kept_session')"
      :description="$t('connections.server.kept_session_description')"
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
      <span class="text-fg-secondary">{{ $t('connections.field.minutes') }}</span>
    </ui-setting-row>
  </ui-setting-list>

  <ui-setting-list :title="$t('connections.section.navigator')">
    <ui-setting-row
      :label="$t('connections.server.show_system')"
      :description="texts.systemNamespaces"
      :for="`${id}-system`"
    >
      <ui-switch :id="`${id}-system`" v-model="form.show_system_schemas" />
    </ui-setting-row>
  </ui-setting-list>
</template>
