<!--
  Top bar of the application, across the whole width of the screen: logo of
  the application with its version next to it (that of the executable, read
  from the server), on the left; on the right, the "Nouveau" button, the
  main action, filled in the primary color, which opens an editor on the
  connection of the active one, its chevron a menu of what it creates: an
  editor, on the connection of the active one or, from its submenu, on a
  connection or one of its databases (`newEditorMenu.ts`), or a connection in
  the connections manager, or a notebook, exports
  manager (`ExportManager`), synchronisation state
  (`SyncStatus`), theme choice, and the account menu, headed by the user
  (initials, name, email address), which opens the user's profile
  (`ProfileDialog`), the connections manager (`ConnectionManager`), the
  library (`LibraryDialog`, also Ctrl-K then O) and the
  preferences, the settings (`PreferencesDialog`).

  The windows it opens are its own: the menu only chooses which one shows.
  The connections manager and the library open through their store, as the
  navigator and the shortcuts open them too.
-->
<script setup lang="ts">
import { Library, Monitor, Moon, Plus, RefreshCw, Server, Settings, Sun, User } from '@lucide/vue'
import { computed, defineAsyncComponent, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { getVersion } from '@/api/version'
import { type ColorMode, colorMode } from '@/utils/colorMode'
import { onceTrue } from '@/utils/onceTrue'
import { useConnectionsStore } from '@/stores/connections'
import { useEditorsStore } from '@/stores/editors'
import { attempt, useLibraryStore } from '@/stores/library'
import { useNamespacesStore } from '@/stores/namespaces'
import { useNotebooksStore } from '@/stores/notebooks'
import { useProfileStore } from '@/stores/profile'
import { useUpdateStore } from '@/stores/update'

import ExportManager from './ExportManager.vue'
import { newEditorItems } from './newEditorMenu'
import PrismeLogo from './PrismeLogo.vue'
import SyncStatus from './SyncStatus.vue'
import UpdatePill from '@/components/update/UpdatePill.vue'
import UpdateRestart from '@/components/update/UpdateRestart.vue'
import { notify } from '@/components/ui/toasts'
import { DOCUMENT_ICONS } from '@/components/tab/documentIcons'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import UiChoiceSwitch from '@/components/ui/UiChoiceSwitch.vue'
import UiSplitButton from '@/components/ui/UiSplitButton.vue'
import type { MenuItem } from '@/components/ui/menuItem'

// Loaded with the first opening of each window.
const ConnectionManager = defineAsyncComponent(
  () => import('@/components/connections/ConnectionManager.vue'),
)
const PreferencesDialog = defineAsyncComponent(() => import('./PreferencesDialog.vue'))
const ProfileDialog = defineAsyncComponent(() => import('./ProfileDialog.vue'))

/**
 * Version of Prisme shown next to its name ("v0.2.0"), `null` as long as the
 * server has not given it.
 */
const version = ref<string | null>(null)

const profile = useProfileStore()
const editors = useEditorsStore()
const connections = useConnectionsStore()
const library = useLibraryStore()
const namespaces = useNamespacesStore()
const notebooks = useNotebooksStore()
const update = useUpdateStore()

onMounted(async () => {
  try {
    version.value = `v${(await getVersion()).version}`
  } catch {
    // Server unreachable: the version stays hidden, nothing else depends on it.
  }
})

onMounted(async () => {
  try {
    await connections.ensureLoaded()
  } catch {
    // Server unreachable: "Éditeur" opens no submenu of connections, its action stays.
  }
})

onMounted(async () => {
  try {
    await notebooks.loadFlavor()
  } catch {
    // Server unreachable: "Carnet" stays out of the menu.
  }
})

onMounted(async () => {
  try {
    await profile.load()
  } catch {
    // Server unreachable: the avatar shows its icon instead of the initials.
  }
})

const { t } = useI18n()

/**
 * Follows the state of the updates while the bar is there; the first reading, if the version
 * has changed since the last visit, opens the preferences on the history of the versions.
 */
onMounted(async () => {
  update.start()
  try {
    await update.refresh()
    if (await update.announceVersion()) {
      preferencesOpen.value = true
    }
  } catch {
    // Server unreachable: no pill, no history; the rest of the bar does not depend on it.
  }
})

onUnmounted(() => update.stop())

/**
 * Choice of the theme, "system" between the two forced ones.
 */
const COLOR_MODES = computed<{ label: string; value: ColorMode; icon: typeof Monitor }[]>(() => [
  { label: t('top-bar.bar.light'), value: 'light', icon: Sun },
  { label: t('top-bar.bar.system'), value: 'system', icon: Monitor },
  { label: t('top-bar.bar.dark'), value: 'dark', icon: Moon },
])

/**
 * Profile window open or closed.
 */
const profileOpen = ref(false)

/**
 * Preferences window open or closed.
 */
const preferencesOpen = ref(false)

/**
 * Has each window been opened once? It is then in the page, and stays there.
 */
const profileLoaded = onceTrue(profileOpen)
const preferencesLoaded = onceTrue(preferencesOpen)
const managerLoaded = onceTrue(() => connections.manager.open)

/**
 * Checks for a newer version, from the account menu: a version found opens the popover of the
 * update, else a message says why not.
 */
async function checkForUpdate(): Promise<void> {
  const found = await update.check()
  if (found) {
    update.popoverOpen = true
  } else if (update.error !== null) {
    notify(update.error, 'error')
  } else {
    notify(t('update.check.up_to_date', { version: update.info?.current ?? '' }))
  }
}

/**
 * Opens a new editor, on the connection of the active one.
 */
function newEditor(): void {
  void editors.create(editors.active?.connectionId ?? null)
}

/**
 * Choices of the menu of the "Nouveau" button: what it creates. "Éditeur" opens an editor on
 * the connection of the active one, and its submenu on a connection of the user's choice.
 */
const newItems = computed<MenuItem[]>(() => {
  const onConnections = newEditorItems(connections.connections, {
    namespacesOf: namespaces.of,
    loadNamespaces: (connectionId) => void namespaces.load(connectionId),
    create: (connectionId, namespace) => void editors.create(connectionId, namespace),
  })
  return [
    {
      label: t('top-bar.bar.new_editor'),
      icon: DOCUMENT_ICONS.editor,
      onSelect: newEditor,
      ...(onConnections.length > 0 && { items: onConnections }),
    },
    // The engine of their results can be left out of a build.
    ...(notebooks.flavor !== null
      ? [
          {
            label: t('top-bar.bar.new_notebook'),
            icon: DOCUMENT_ICONS.notebook,
            onSelect: () => void notebooks.create(),
          },
        ]
      : []),
    {
      label: t('top-bar.bar.new_connection'),
      icon: Server,
      onSelect: () => connections.openManager('new'),
    },
  ]
})

/**
 * Choices of the account menu, opened from the avatar.
 */
const menuItems = computed<MenuItem[]>(() => [
  { label: t('top-bar.bar.profile'), icon: User, onSelect: () => (profileOpen.value = true) },
  { label: t('top-bar.bar.connections'), icon: Server, onSelect: () => connections.openManager() },
  {
    label: t('top-bar.bar.library'),
    icon: Library,
    onSelect: () => void attempt(() => library.show()),
  },
  {
    label: t('top-bar.bar.preferences'),
    icon: Settings,
    onSelect: () => (preferencesOpen.value = true),
  },
  ...(update.info?.enabled === false
    ? []
    : [
        {
          label: t('update.check.menu'),
          icon: RefreshCw,
          onSelect: () => void checkForUpdate(),
        },
      ]),
])
</script>

<template>
  <header class="flex items-center justify-between gap-3 border-b border-line px-4 py-3">
    <!-- Logo, then version in small type, centered on it. -->
    <div class="flex items-center gap-3">
      <h1><prisme-logo /></h1>
      <span v-if="version" class="text-xs leading-none text-fg-faint">{{ version }}</span>
      <update-pill />
    </div>
    <div class="flex items-center gap-3">
      <ui-split-button
        :icon="Plus"
        :label="$t('top-bar.bar.new')"
        :items="newItems"
        :menu-label="$t('top-bar.bar.new_choose')"
        @click="newEditor"
      />
      <export-manager />
      <sync-status />
      <ui-choice-switch v-model="colorMode" :items="COLOR_MODES" :label="$t('top-bar.bar.theme')" />
      <ui-dropdown-menu :items="menuItems">
        <!-- Round avatar with the user's initials, the user icon before they are known. -->
        <button
          type="button"
          class="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full bg-primary/15 text-sm leading-none font-semibold text-primary select-none hover:bg-primary hover:text-on-primary data-[state=open]:bg-primary data-[state=open]:text-on-primary"
          :aria-label="$t('top-bar.bar.account')"
        >
          <template v-if="profile.initials">{{ profile.initials }}</template>
          <user v-else class="size-4" />
        </button>
        <template v-if="profile.profile" #header>
          <!-- The user: avatar, name, then the email address unless it stands for the name. -->
          <div class="flex items-center gap-3">
            <span
              class="grid size-10 shrink-0 place-items-center rounded-full bg-primary/15 font-semibold text-primary"
              aria-hidden="true"
            >
              {{ profile.initials }}
            </span>
            <div class="flex min-w-0 flex-col">
              <span class="truncate font-medium text-fg-strong">{{ profile.displayName }}</span>
              <span
                v-if="profile.displayName !== profile.profile.email"
                class="truncate text-sm text-fg-secondary"
              >
                {{ profile.profile.email }}
              </span>
            </div>
          </div>
        </template>
      </ui-dropdown-menu>
    </div>
    <profile-dialog v-if="profileLoaded" v-model:open="profileOpen" />
    <connection-manager v-if="managerLoaded" />
    <preferences-dialog v-if="preferencesLoaded" v-model:open="preferencesOpen" />
    <update-restart />
  </header>
</template>
