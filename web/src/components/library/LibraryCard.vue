<!--
  Card of the editor selected in the library, on the right, changed in
  place: its name, description and badges, then its place, its connection
  and its last change.

  - Saved editor: each change is saved as soon as it is made (the name and
    the description when their field is left). Buttons: open it, take it
    out of the library.
  - Draft being saved: its card, a title naming it, and the button that
    saves it in the folder shown, named under Emplacement (a long path in
    the button would widen the card); Annuler gives up.
  - Other draft: open it, or start saving it.

  The badges are typed in their field (`LibraryBadgeInput`), which offers
  those other editors carry.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { LibraryEditor } from '@/api/generated/LibraryEditor'
import { useConnectionsStore } from '@/stores/connections'
import { attempt, cardOf, useLibraryStore } from '@/stores/library'

import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import { TEXT_AREA } from '@/components/ui/inputField'

import LibraryBadgeInput from './LibraryBadgeInput.vue'
import { formatWhen } from './libraryDates'
import { folderLabel } from './libraryView'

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
const { t } = useI18n()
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

// A saved editor saves its badges as soon as they change.
watch(badges, (now, before) => {
  if (JSON.stringify(now) !== JSON.stringify(before)) {
    commit()
  }
})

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
  return props.editor.saved ? folderLabel(folders, props.editor.folder_id) : t('library.draft')
})

/**
 * Connection of the editor, `undefined` for none.
 */
const connection = computed(() =>
  connections.connections.find((item) => item.id === props.editor.connection_id),
)

/**
 * Badges of the library that other editors carry: those that stay once
 * this editor drops them.
 */
const offered = computed(() => {
  const library = store.library
  if (library === null) {
    return []
  }
  const carried = new Set(
    library.editors.filter((item) => item.id !== props.editor.id).flatMap((item) => item.badges),
  )
  return library.badges.filter((badge) => carried.has(badge.id))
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
    :aria-label="$t('library.card.label')"
  >
    <h3 v-if="saving" class="text-lg font-semibold text-fg-strong">
      {{ $t('library.card.save_title', { name: editor.name }) }}
    </h3>
    <label class="flex flex-col gap-1">
      <span class="font-medium text-fg-strong">{{ $t('library.card.name') }}</span>
      <ui-input v-model="name" maxlength="100" @blur="commit" @keydown.enter="commit" />
    </label>
    <label class="flex flex-col gap-1">
      <span class="font-medium text-fg-strong">{{ $t('library.card.description') }}</span>
      <textarea v-model="description" rows="3" maxlength="300" :class="TEXT_AREA" @blur="commit" />
    </label>
    <div class="flex flex-col gap-1">
      <span class="font-medium text-fg-strong">{{ $t('library.badges') }}</span>
      <library-badge-input v-model="badges" :known="store.library?.badges ?? []" :offered />
    </div>
    <dl class="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1 text-sm">
      <dt class="text-fg-secondary">{{ $t('library.card.place') }}</dt>
      <dd class="text-fg-strong">{{ place }}</dd>
      <dt class="text-fg-secondary">{{ $t('library.card.connection') }}</dt>
      <dd class="flex flex-wrap items-center gap-2 text-fg-strong">
        <template v-if="connection">
          <connection-flavor-badge
            v-if="connection.probe"
            :flavor="connection.probe.flavor"
            :version="connection.probe.version"
          />
          {{ connection.name }}
        </template>
        <template v-else>{{ $t('library.card.none') }}</template>
      </dd>
      <dt class="text-fg-secondary">{{ $t('library.card.modified') }}</dt>
      <dd class="text-fg-strong">{{ formatWhen(editor.updated_at, Date.now()) }}</dd>
    </dl>
    <div class="flex flex-wrap gap-2">
      <template v-if="saving">
        <ui-button variant="solid" tone="primary" :label="$t('library.card.save')" @click="save" />
        <ui-button variant="ghost" :label="$t('library.card.cancel')" @click="cancel" />
      </template>
      <template v-else>
        <ui-button
          variant="solid"
          tone="primary"
          :label="$t('library.card.open')"
          @click="emit('open', editor.id)"
        />
        <ui-button
          v-if="editor.saved"
          variant="outline"
          tone="error"
          :label="$t('library.card.remove')"
          @click="attempt(() => store.unsave(editor.id))"
        />
        <ui-button
          v-else
          variant="outline"
          :label="$t('library.card.save')"
          @click="attempt(() => store.save(editor.id))"
        />
      </template>
    </div>
  </aside>
</template>
