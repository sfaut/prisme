<!--
  Window that asks for the location of a new file where a database goes: the
  copy of a database in memory ("Enregistrer dans un fichier…" of the
  navigator), the import of a remote database (form of a connection,
  navigator). The location is an absolute path on the machine of Prisme's
  server, of a file that does not exist yet; the server refuses it otherwise.

  Open while a database waits for its file (`v-model:database`, the name of
  the database); confirmed, it emits `confirm` with the location typed, and
  closes.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { LENGTHS } from '@/components/connections/connectionForm'
import UiButton from '@/components/ui/UiButton.vue'
import UiDialog from '@/components/ui/UiDialog.vue'
import UiField from '@/components/ui/UiField.vue'
import UiInput from '@/components/ui/UiInput.vue'

const props = defineProps<{
  /**
   * Title of the window, the action it confirms (`Enregistrer dans un fichier`).
   */
  title: string
  /**
   * What happens to the database, given its name.
   */
  describe: (database: string) => string
  /**
   * Example of a location, in the field.
   */
  placeholder: string
  /**
   * Label of the button that confirms (`Enregistrer`, `Importer`).
   */
  confirmLabel: string
}>()

/**
 * Name of the database that waits for its file, `null` if none: the window
 * is open while there is one.
 */
const database = defineModel<string | null>('database', { required: true })

const emit = defineEmits<{
  /**
   * The user gives the file at `location` to the database `database`.
   */
  confirm: [database: string, location: string]
}>()

/**
 * Location typed, an absolute path on the machine of Prisme's server.
 */
const location = ref('')

// Each opening starts from an empty field.
watch(database, () => {
  location.value = ''
})

/**
 * Is the window open?
 */
const open = computed({
  get: () => database.value !== null,
  set: (isOpen) => {
    if (!isOpen) {
      database.value = null
    }
  },
})

/**
 * Sentence under the title, for the database that waits.
 */
const description = computed(() => (database.value === null ? '' : props.describe(database.value)))

/**
 * Gives the location, and closes the window.
 */
function confirm(): void {
  const waiting = database.value
  const typed = location.value.trim()
  if (waiting === null || typed === '') {
    return
  }
  database.value = null
  emit('confirm', waiting, typed)
}
</script>

<template>
  <ui-dialog v-model:open="open" :title="title" :description="description">
    <form class="flex flex-col gap-3" @submit.prevent="confirm">
      <ui-field label="Fichier">
        <ui-input
          v-model="location"
          :maxlength="LENGTHS.location"
          :placeholder="placeholder"
          spellcheck="false"
        />
      </ui-field>
      <p class="text-sm text-fg-secondary">
        Chemin absolu sur la machine du serveur de Prisme. Un fichier qui existe déjà est refusé.
      </p>
    </form>
    <template #footer>
      <div class="flex w-full justify-end gap-3">
        <ui-button label="Annuler" @click="database = null" />
        <ui-button
          :label="confirmLabel"
          variant="solid"
          tone="primary"
          :disabled="location.trim() === ''"
          @click="confirm"
        />
      </div>
    </template>
  </ui-dialog>
</template>
