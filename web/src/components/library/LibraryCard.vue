<!--
  Card of the editor selected in the library, on the right, changed in
  place: its name, description and badges, then its place, its connection
  and its last change.

  - Saved editor: each change is saved as soon as it is made (the name and
    the description when their field is left). Buttons: open it, take it
    out of the library.
  - Draft being saved: its card, a title naming it, and the button that
    saves it in the folder shown; Annuler gives up.
  - Other draft: open it, or start saving it.

  A badge is added by typing its name (Enter), or by choosing one of the
  existing badges offered under the field.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import type { LibraryEditor } from '@/api/generated/LibraryEditor'
import { useConnectionsStore } from '@/stores/connections'
import { attempt, cardOf, useLibraryStore } from '@/stores/library'

import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import { TEXT_AREA } from '@/components/ui/inputField'

import LibraryBadge from './LibraryBadge.vue'
import { formatWhen } from './libraryDates'
import { folded, folderLabel } from './libraryView'

const props = defineProps<{
  /**
   * Editor of the card.
   */
  editor: LibraryEditor
}>()

const emit = defineEmits<{
  /**
   * The user opens the editor.
   */
  open: [id: number]
}>()

const store = useLibraryStore()
const connections = useConnectionsStore()

/**
 * Name typed.
 */
const name = ref('')

/**
 * Description typed.
 */
const description = ref('')

/**
 * Names of the badges of the card.
 */
const badges = ref<string[]>([])

/**
 * Name of a badge being typed.
 */
const newBadge = ref('')

// The fields start from the card of each editor shown.
watch(
  () => props.editor,
  (editor) => {
    if (store.library !== null) {
      const card = cardOf(editor, store.library)
      name.value = card.name
      description.value = card.description
      badges.value = card.badges
    }
  },
  { immediate: true },
)

/**
 * Is the card that of a draft being saved?
 */
const saving = computed(() => store.savingId === props.editor.id)

/**
 * Folder where the draft being saved goes: the folder shown, the root from a view.
 */
const target = computed(() => (store.place.kind === 'folder' ? store.place.id : null))

/**
 * Text of the place of the editor.
 */
const place = computed(() => {
  const folders = store.library?.folders ?? []
  if (saving.value) {
    return folderLabel(folders, target.value)
  }
  return props.editor.saved ? folderLabel(folders, props.editor.folder_id) : 'Brouillon'
})

/**
 * Connection of the editor, `undefined` for none.
 */
const connection = computed(() =>
  connections.connections.find((item) => item.id === props.editor.connection_id),
)

/**
 * Hue of each badge already known, by folded name.
 */
const hues = computed(
  () => new Map((store.library?.badges ?? []).map((badge) => [folded(badge.name), badge.hue])),
)

/**
 * Existing badges the editor does not carry, those whose name holds the
 * text typed.
 */
const suggestions = computed(() => {
  const carried = new Set(badges.value.map(folded))
  const typed = folded(newBadge.value.trim())
  return (store.library?.badges ?? []).filter(
    (badge) => !carried.has(folded(badge.name)) && folded(badge.name).includes(typed),
  )
})

/**
 * Saves the card of a saved editor, if it changed.
 */
function commit(): void {
  if (!props.editor.saved || saving.value || store.library === null) {
    return
  }
  const card = {
    ...cardOf(props.editor, store.library),
    name: name.value,
    description: description.value,
    badges: badges.value,
  }
  const before = cardOf(props.editor, store.library)
  if (JSON.stringify(card) !== JSON.stringify(before)) {
    void attempt(() => store.saveCard(props.editor.id, card))
  }
}

/**
 * Adds a badge to the card, once; a saved editor saves it at once.
 *
 * @param badge Name of the badge.
 */
function addBadge(badge: string): void {
  const cleaned = badge.trim().replace(/\s+/gu, ' ')
  newBadge.value = ''
  if (cleaned !== '' && !badges.value.some((item) => folded(item) === folded(cleaned))) {
    badges.value = [...badges.value, cleaned]
    commit()
  }
}

/**
 * Takes a badge off the card; a saved editor saves it at once.
 *
 * @param badge Name of the badge.
 */
function removeBadge(badge: string): void {
  badges.value = badges.value.filter((item) => item !== badge)
  commit()
}

/**
 * Saves the draft in the folder shown.
 */
function save(): void {
  void attempt(() =>
    store.saveCard(props.editor.id, {
      name: name.value,
      description: description.value,
      folder_id: target.value,
      badges: badges.value,
    }),
  )
}

/**
 * Gives up saving the draft.
 */
function cancel(): void {
  store.savingId = null
  store.select(null)
}
</script>

<template>
  <aside
    class="flex w-96 shrink-0 flex-col gap-4 overflow-y-auto border-s border-line bg-surface-raised p-4"
    aria-label="Fiche de l’éditeur"
  >
    <h3 v-if="saving" class="text-lg font-semibold text-fg-strong">
      Enregistrer « {{ editor.name }} »
    </h3>
    <label class="flex flex-col gap-1">
      <span class="font-medium text-fg-strong">Nom</span>
      <ui-input v-model="name" maxlength="100" @blur="commit" @keydown.enter="commit" />
    </label>
    <label class="flex flex-col gap-1">
      <span class="font-medium text-fg-strong">Description</span>
      <textarea v-model="description" rows="3" maxlength="300" :class="TEXT_AREA" @blur="commit" />
    </label>
    <div class="flex flex-col gap-2">
      <label class="flex flex-col gap-1">
        <span class="font-medium text-fg-strong">Badges</span>
        <ui-input
          v-model="newBadge"
          small
          maxlength="50"
          placeholder="Ajouter un badge"
          @keydown.enter.prevent="addBadge(newBadge)"
        />
      </label>
      <div v-if="badges.length > 0" class="flex flex-wrap gap-1">
        <library-badge
          v-for="badge in badges"
          :key="badge"
          :name="badge"
          :hue="hues.get(folded(badge)) ?? 'blue'"
          removable
          @remove="removeBadge(badge)"
        />
      </div>
      <div v-if="suggestions.length > 0" class="flex flex-wrap gap-1">
        <button
          v-for="badge in suggestions"
          :key="badge.id"
          type="button"
          class="cursor-pointer rounded-full opacity-60 hover:opacity-100"
          :aria-label="`Ajouter le badge ${badge.name}`"
          @click="addBadge(badge.name)"
        >
          <library-badge :name="badge.name" :hue="badge.hue" />
        </button>
      </div>
    </div>
    <dl class="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1 text-sm">
      <dt class="text-fg-secondary">Emplacement</dt>
      <dd class="text-fg-strong">{{ place }}</dd>
      <dt class="text-fg-secondary">Connexion</dt>
      <dd class="flex flex-wrap items-center gap-2 text-fg-strong">
        <template v-if="connection">
          <connection-flavor-badge
            v-if="connection.probe"
            :flavor="connection.probe.flavor"
            :version="connection.probe.version"
          />
          {{ connection.name }}
        </template>
        <template v-else>Aucune</template>
      </dd>
      <dt class="text-fg-secondary">Modifié</dt>
      <dd class="text-fg-strong">{{ formatWhen(editor.updated_at, Date.now()) }}</dd>
    </dl>
    <div class="flex flex-wrap gap-2">
      <template v-if="saving">
        <ui-button
          variant="solid"
          tone="primary"
          :label="`Enregistrer dans « ${place} »`"
          @click="save"
        />
        <ui-button variant="ghost" label="Annuler" @click="cancel" />
      </template>
      <template v-else>
        <ui-button variant="solid" tone="primary" label="Ouvrir" @click="emit('open', editor.id)" />
        <ui-button
          v-if="editor.saved"
          variant="outline"
          tone="error"
          label="Retirer de la bibliothèque"
          @click="attempt(() => store.unsave(editor.id))"
        />
        <ui-button
          v-else
          variant="outline"
          label="Enregistrer"
          @click="attempt(() => store.save(editor.id))"
        />
      </template>
    </div>
  </aside>
</template>
