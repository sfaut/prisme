<!--
  Window "Attacher une base", asked by the "⋮" menu of a source that
  attaches databases (`Capabilities.attachments`) in the navigator: the origin of the database
  (an existing file, or a database in memory), its alias and its location.
  "Pour cette session" attaches it to the editor's session until it ends;
  "Dans la connexion" also adds it to the connection, which attaches it to
  every session, without closing this one. A database refused (schema taken,
  file missing) shows as an error of the session.

  Open while a source waits for its database (`v-model:source`, its name);
  confirmed, it emits `attach` and closes. The names its engine takes (that
  of the main database, the reserved ones) are refused before the server
  refuses them (`rules`). Opened from a database file of an allowed folder,
  its location is filled with the path of that file (`initialLocation`).
-->
<script setup lang="ts">
import { FileCheck, MemoryStick } from '@lucide/vue'
import { computed, ref, watch } from 'vue'

import { isTakenName } from '@/api/filesRules'
import type { FilesRules } from '@/api/generated/FilesRules'
import { LENGTHS, schemeOf } from '@/components/connections/connectionForm'
import ConnectionSchemeBadge from '@/components/connections/ConnectionSchemeBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiField from '@/components/ui/UiField.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

/**
 * Origin of the database attached: a file that exists, or memory.
 */
type AttachOrigin = 'existing' | 'memory'

/**
 * Origins offered.
 */
const ORIGINS = [
  { value: 'existing' as const, label: 'Fichier existant', icon: FileCheck },
  { value: 'memory' as const, label: 'En mémoire', icon: MemoryStick },
]

/**
 * What the window says under the fields, by origin.
 */
const HINTS: Record<AttachOrigin, string> = {
  existing: 'Chemin absolu sur la machine du serveur de Prisme, ou adresse https.',
  memory: 'Vide, partagée par les requêtes de la session.',
}

/**
 * Name of the source that waits for a database, `null` if none: the window
 * is open while there is one.
 */
const source = defineModel<string | null>('source', { required: true })

const props = defineProps<{
  /**
   * Rules of the databases of the engine of the source, `null` if unknown:
   * the server then alone refuses a name it takes.
   */
  rules: FilesRules | null
  /**
   * Name of the main database of the session, as its engine gives it.
   */
  main: string
  /**
   * Location the window opens with, that of a database file chosen in the
   * navigator; empty otherwise.
   */
  initialLocation?: string
}>()

const emit = defineEmits<{
  /**
   * The user attaches the database: to the session, and with `save` to the
   * connection too.
   */
  attach: [alias: string, location: string, save: boolean]
}>()

/**
 * Origin chosen.
 */
const origin = ref<AttachOrigin>('existing')

/**
 * Schema typed.
 */
const alias = ref('')

/**
 * Location typed, for an existing file.
 */
const location = ref('')

// Each opening starts from empty fields, the location given aside.
watch(source, () => {
  origin.value = 'existing'
  alias.value = ''
  location.value = props.initialLocation ?? ''
})

/**
 * Is the window open?
 */
const open = computed({
  get: () => source.value !== null,
  set: (isOpen) => {
    if (!isOpen) {
      source.value = null
    }
  },
})

/**
 * Protocol of the location typed, `null` while it says none.
 */
const scheme = computed(() => schemeOf(location.value))

/**
 * Names the engine takes, said when the schema typed is one of them:
 * `Les schémas main et temp sont réservés.`
 */
const reservedText = computed(() => {
  const names = props.rules === null ? [] : [props.main, ...props.rules.reserved_names]
  return names.length === 1
    ? `Le schéma ${names[0]} est réservé.`
    : `Les schémas ${names.slice(0, -1).join(', ')} et ${names[names.length - 1]} sont réservés.`
})

/**
 * Why the database cannot be attached yet, `null` if it can: a schema
 * missing or reserved, a location missing.
 */
const blocker = computed(() => {
  const name = alias.value.trim()
  if (name === '') {
    return 'schema'
  }
  if (props.rules !== null && isTakenName(props.rules, props.main, name)) {
    return 'reserved'
  }
  return origin.value === 'existing' && location.value.trim() === '' ? 'location' : null
})

/**
 * Attaches the database, and closes the window.
 *
 * @param save Is it also added to the connection?
 */
function attach(save: boolean): void {
  if (blocker.value !== null) {
    return
  }
  const typed = origin.value === 'memory' ? ':memory:' : location.value.trim()
  source.value = null
  emit('attach', alias.value.trim(), typed, save)
}
</script>

<template>
  <ui-dialog
    v-model:open="open"
    title="Attacher une base"
    :description="`À la source « ${source} », sous un schéma de son choix.`"
  >
    <form class="flex flex-col gap-3" @submit.prevent="attach(false)">
      <ui-field label="Origine">
        <ui-select v-model="origin" :items="ORIGINS" label="Origine" />
      </ui-field>
      <ui-field label="Schéma">
        <ui-input
          v-model="alias"
          :maxlength="LENGTHS.alias"
          placeholder="archive"
          spellcheck="false"
        />
      </ui-field>
      <ui-field v-if="origin === 'existing'" label="Fichier">
        <span class="flex min-w-0 items-center gap-2">
          <ui-input
            v-model="location"
            :maxlength="LENGTHS.location"
            placeholder="D:\data\archive.db"
            spellcheck="false"
            class="min-w-0 flex-1"
          />
          <connection-scheme-badge v-if="scheme" :scheme="scheme" />
        </span>
      </ui-field>
      <p class="text-sm text-fg-secondary">
        {{ blocker === 'reserved' ? reservedText : HINTS[origin] }}
      </p>
    </form>
    <template #footer>
      <div class="flex w-full justify-end gap-3">
        <ui-button label="Annuler" @click="source = null" />
        <ui-button label="Pour cette session" :disabled="blocker !== null" @click="attach(false)" />
        <ui-button
          label="Dans la connexion"
          variant="solid"
          tone="primary"
          :disabled="blocker !== null"
          @click="attach(true)"
        />
      </div>
    </template>
  </ui-dialog>
</template>
