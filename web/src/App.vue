<!--
  Layout of the screen: on top, the application bar (`TopBar`), across the
  whole width; below, the frame of the documents: their tabs (`DocumentTabBar`),
  across the whole width, then three columns: on the left, the object
  navigator; in the middle, the view of the active editor (`EditorView`):
  its connection, its session and its result tabs; on the right, the data
  explorer (`ExplorerPanel`). Under the three columns, as wide as them, the
  console of the editor (`ConsolePanel`). The columns share the width, and
  the columns and the console the height, in splitters of Prisme
  (`split/`): dragging the line between two panels moves it, to the pixel,
  within their bounds (a drag stops where the editors would go below
  `--editors-min-width` or `--editors-min-height`; the browser shares the
  room of the window without them), and the panels, open or
  closed with their sizes, are part of the display of the editor, saved
  with it on the server side (`editorDisplays` store). On the left of each
  editor's tab, down to its bottom, its activity bar (`EditorActivityBar`)
  opens and closes the panels: a closed panel takes no room, and its line
  goes with it; a drag of a line below the smallest size of its panel closes
  it too. The object navigator is open by default, the console and the
  data explorer closed. Layout in Tailwind classes.

  Each editor has its own object navigator, data explorer and console, in
  its tab.
  The navigator acts on its editor: the chosen source becomes its
  connection, an opened table or a chosen database (`USE`) runs there, and
  "Déconnecter" closes its session, which any of these actions on its source
  opens again. The explorer shows the values selected in the grid of its
  editor. The navigator keeps its tree with the display of its editor
  (`navigator` store).
  The tabs of all the editors stay mounted, navigator, view and explorer:
  each view keeps its session (and its transactions) open, even when
  another editor is displayed. The console of the active editor alone is
  mounted: the lists of the console are those of the editor on screen
  (`console` store). Closing a session rolls its open transaction
  back: while one is open, "Déconnecter", closing the editor and changing
  its source ask for a confirmation first (changing or deleting the
  connection is confirmed in its own window).

  Transient messages (`notify`) show at the bottom right (`UiToaster`); the
  tooltips of every element (`v-tooltip`), in a single bubble (`UiTooltip`).
-->
<script setup lang="ts">
import { errorMessage } from '@/api/errorMessage'
import { Database } from '@lucide/vue'
import { TabsContent, TabsRoot } from 'reka-ui'
import {
  computed,
  defineAsyncComponent,
  nextTick,
  onMounted,
  onUnmounted,
  ref,
  shallowReactive,
  watch,
} from 'vue'
import { useI18n } from 'vue-i18n'

import type { AttachedDatabase } from './api/generated/AttachedDatabase'
import type { Namespace } from './api/generated/Namespace'
import type { Panels } from './api/generated/Panels'
import type { SessionStatus } from './api/querySession/state'

import { useConnectionsStore } from './stores/connections'
import { useConsoleStore } from './stores/console'
import { useDocumentsStore } from './stores/documents'
import { useEditorDisplaysStore } from './stores/editorDisplays'
import { type EditorEntry, useEditorsStore } from './stores/editors'
import { useLibraryStore } from './stores/library'
import { useNotebooksStore } from './stores/notebooks'
import { onceTrue } from './utils/onceTrue'
import { showEditor } from './components/ui/toasts'

import TopBar from '@/components/top-bar/TopBar.vue'
import ConsolePanel from '@/components/console/ConsolePanel.vue'
import DocumentTabBar from '@/components/tab/DocumentTabBar.vue'
import NavigatorPanel from '@/components/navigator/NavigatorPanel.vue'
import type { NavigatorFile } from '@/components/navigator/navigatorNodes'
import EditorView from '@/components/editor/EditorView.vue'
import EditorActivityBar from '@/components/editor/EditorActivityBar.vue'
import SplitGroup from './components/split/SplitGroup.vue'
import SplitHandle from './components/split/SplitHandle.vue'
import SplitPanel from './components/split/SplitPanel.vue'
import UiMessage from './components/ui/UiMessage.vue'
import UiButton from './components/ui/UiButton.vue'
import UiDialog from './components/ui/UiDialog.vue'
import UiToaster from './components/ui/UiToaster.vue'
import UiTooltip from './components/ui/UiTooltip.vue'
import { type Message } from '@/api/messages'

/**
 * What is not on screen when the page opens is in files of its own, loaded with its first opening:
 * the data explorer, the library, and the view of a notebook with the libraries of its text cells.
 */
const ExplorerPanel = defineAsyncComponent(() => import('@/components/explorer/ExplorerPanel.vue'))
const LibraryDialog = defineAsyncComponent(() => import('@/components/library/LibraryDialog.vue'))
const NotebookView = defineAsyncComponent(() => import('@/components/notebook/NotebookView.vue'))

const { t } = useI18n()
const connections = useConnectionsStore()
const documents = useDocumentsStore()
const editors = useEditorsStore()
const notebooks = useNotebooksStore()
const library = useLibraryStore()

/**
 * Has the library been opened once? It is then in the page, and stays there.
 */
const libraryLoaded = onceTrue(() => library.open)

const displays = useEditorDisplaysStore()

/**
 * Panels of an editor's tab, part of its display.
 *
 * @param editorId Id of the editor.
 */
function panelsOf(editorId: number): Panels {
  return displays.displayOf(editorId).panels
}
const consoleStore = useConsoleStore()

// The lists of the console are those of the active editor, followed while
// its console is open, the only one mounted.
watch(
  () => {
    const id = editors.active?.id ?? null
    return id !== null && panelsOf(id).console.open ? id : null
  },
  (id) => consoleStore.follow(id),
  { immediate: true },
)
onUnmounted(() => consoleStore.follow(null))

// The notifications go to the debug log of the editor on screen.
watch(() => editors.active?.id ?? null, showEditor, { immediate: true })

/**
 * Error loading or saving the documents, `null` if none.
 */
const documentsError = ref<Message | null>(null)

/**
 * Current database of each editor's session (it changes with `USE`); that
 * of the active editor is shown in bold in the navigator.
 */
const namespaces = ref<Record<number, Namespace>>({})

/**
 * Databases attached to each editor's session, for a source held in files:
 * the navigator shows where each one lies.
 */
const sessionDatabases = ref<Record<number, AttachedDatabase[] | null>>({})

/**
 * Stage of each editor's session; that of the active editor enables
 * "Déconnecter" in the navigator.
 */
const statuses = ref<Record<number, SessionStatus>>({})

/**
 * What ends a session: "Déconnecter", closing of the editor, change of its
 * source.
 */
type Ending = 'disconnect' | 'close' | 'close_notebook' | 'change'

/**
 * Title of the confirmation window and label of its button, per ending.
 */
const ENDING_TEXTS: Record<Ending, () => { title: string; confirm: string }> = {
  disconnect: () => ({
    title: t('app.ending.disconnect.title'),
    confirm: t('app.ending.disconnect.confirm'),
  }),
  close: () => ({
    title: t('app.ending.close.title'),
    confirm: t('app.ending.close.confirm'),
  }),
  close_notebook: () => ({
    title: t('app.ending.close_notebook.title'),
    confirm: t('app.ending.close.confirm'),
  }),
  change: () => ({
    title: t('app.ending.change.title'),
    confirm: t('app.ending.change.confirm'),
  }),
}

/**
 * Ending of a session whose transaction is open, last asked for, with the
 * answer to give (`null` once given). Kept after the confirmation window
 * closes, which keeps its texts while it fades out.
 */
const ending = ref<{ action: Ending; answer: ((confirmed: boolean) => void) | null } | null>(null)

/**
 * Is the confirmation window of `ending` open?
 */
const endingOpen = ref(false)

/**
 * May the session of an editor end? At once without a transaction open;
 * otherwise once the user confirms, which rolls the transaction back.
 *
 * @param editorId Id of the editor.
 * @param action What ends the session.
 * @returns Whether the session may end.
 */
function mayEnd(editorId: number, action: Ending): Promise<boolean> {
  if (!editors.transactions[editorId]) {
    return Promise.resolve(true)
  }
  answerEnding(false)
  return new Promise((answer) => {
    ending.value = { action, answer }
    endingOpen.value = true
  })
}

/**
 * Gives the answer of the confirmation window, and closes it.
 *
 * @param confirmed Does the user confirm the end of the session?
 */
function answerEnding(confirmed: boolean): void {
  endingOpen.value = false
  const answer = ending.value?.answer
  if (ending.value) {
    ending.value.answer = null
  }
  answer?.(confirmed)
}

// Escape or a click outside the window: no.
watch(endingOpen, (open) => {
  if (!open) {
    answerEnding(false)
  }
})

/**
 * Stage of an editor's session, `null` without a session (an editor without
 * a connection).
 *
 * @param editor Editor.
 */
function statusOf(editor: EditorEntry): SessionStatus | null {
  if (!connectionOf(editor.connectionId)) {
    return null
  }
  return statuses.value[editor.id] ?? null
}

/**
 * Current namespace of an editor's session, `null` if none or if the session
 * is closed.
 *
 * @param editor Editor.
 */
function namespaceOf(editor: EditorEntry): Namespace | null {
  if (statusOf(editor) === 'closed') {
    return null
  }
  return namespaces.value[editor.id] ?? null
}

/**
 * Databases attached to an editor's session, `null` if unknown or if the
 * session is closed.
 *
 * @param editor Editor.
 */
function sessionDatabasesOf(editor: EditorEntry): AttachedDatabase[] | null {
  if (statusOf(editor) === 'closed') {
    return null
  }
  return sessionDatabases.value[editor.id] ?? null
}

/**
 * Number of reopenings asked from the navigator, by editor (source of a
 * closed session chosen again, `connectEditor`): changing the key of its
 * view reopens its session, on the database chosen for its opening.
 * Changing its connection reopens it too. "Reconnecter" and a run on the
 * closed session reopen it in the view itself.
 */
const attempts = ref<Record<number, number>>({})

/**
 * Namespace chosen in the navigator for the session that opens, by editor:
 * the session opens on it at once, in place of the connection's namespace.
 * Forgotten once that session is open (or has failed).
 */
const openingNamespaces = ref<Record<number, Namespace>>({})

/**
 * Mounted views of the editors, by editor, to start a query there from its
 * navigator.
 */
const views = shallowReactive(new Map<number, InstanceType<typeof EditorView>>())

/**
 * Active document, in the form expected by Reka UI's tabs.
 */
const activeTab = computed({
  get: () => documents.activeId ?? 0,
  set: (id: string | number) => documents.activate(Number(id)),
})

/**
 * Connection of an editor, `null` if none (or deleted).
 *
 * @param connectionId Id of the editor's connection.
 */
function connectionOf(connectionId: number | null) {
  return connections.connections.find((connection) => connection.id === connectionId) ?? null
}

/**
 * Reports a failure loading or saving the documents.
 *
 * @param failure Received error.
 */
function report(failure: unknown): void {
  documentsError.value = errorMessage(failure)
}

onMounted(() => {
  documents.load().catch(report)
})

// The source highlighted in the navigator is the connection of the active editor.
watch(
  () => editors.active?.connectionId ?? null,
  (connectionId) => {
    connections.selectedId = connectionId
  },
)

// A created (or deleted) connection becomes (or stops being) that of the
// active editor; a created one after a confirmation if its transaction is
// open, else the editor keeps its source. A deleted one has closed the
// session already.
watch(
  () => connections.selectedId,
  async (connectionId) => {
    const editor = editors.active
    if (!editor || editor.connectionId === connectionId) {
      return
    }
    if (connectionId !== null && !(await mayEnd(editor.id, 'change'))) {
      connections.selectedId = editor.connectionId
      return
    }
    editors.setConnection(editor.id, connectionId).catch(report)
  },
)

/**
 * Gives a connection to an editor. Its closed session reopens when the
 * connection stays the same: choosing its source again in the navigator
 * reconnects it, like "Reconnecter", but on the database of the connection.
 *
 * Another connection closes the session: after a confirmation if its
 * transaction is open.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the connection.
 * @param namespace
 *     Namespace to open the session on, when a session opens; absent: that
 *     of the connection.
 * @returns
 *     `opens` if a session opens (other connection, or closed session),
 *     `keeps` if the open session stays, `cancelled` if the user keeps the
 *     transaction and the connection.
 */
async function connectEditor(
  editorId: number,
  connectionId: number,
  namespace?: Namespace,
): Promise<'opens' | 'keeps' | 'cancelled'> {
  const editor = editors.editors.find((item) => item.id === editorId)
  if (!editor) {
    return 'keeps'
  }
  if (editor.connectionId !== connectionId && !(await mayEnd(editorId, 'change'))) {
    return 'cancelled'
  }
  const reopens = editor.connectionId === connectionId && statuses.value[editorId] === 'closed'
  const opens = reopens || editor.connectionId !== connectionId
  // The source chosen again reopens on its own database, in place of the
  // last current namespace of the editor, on which a session opens otherwise.
  const settings = connectionOf(connectionId)?.settings
  const own =
    settings?.family === 'server'
      ? settings.database_name === ''
        ? []
        : [settings.database_name]
      : undefined
  const opening = namespace ?? (reopens ? own : undefined)
  if (opens && opening !== undefined) {
    openingNamespaces.value[editorId] = opening
  }
  if (reopens) {
    attempts.value[editorId] = (attempts.value[editorId] ?? 0) + 1
  }
  await editors.setConnection(editorId, connectionId)
  return opens ? 'opens' : 'keeps'
}

/**
 * Follows the stage of an editor's session: the database chosen for its
 * opening is forgotten once it is open, so that "Reconnecter" opens on the
 * connection's database again.
 *
 * @param editorId Id of the editor.
 * @param status Stage of its session.
 */
function followStatus(editorId: number, status: SessionStatus): void {
  statuses.value[editorId] = status
  if (status !== 'connecting') {
    delete openingNamespaces.value[editorId]
  }
}

/**
 * Gives a connection to an editor, then waits for its view (reopened on this
 * connection) to be mounted.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the connection.
 * @returns The view of the editor, absent if there is none.
 */
async function cellOn(editorId: number, connectionId: number) {
  if ((await connectEditor(editorId, connectionId)) === 'cancelled') {
    return undefined
  }
  await nextTick()
  return views.get(editorId)
}

/**
 * Shows the content of a table chosen in the navigator of an editor, in that
 * editor. A table of another source first gives this connection to the
 * editor: the query starts as soon as its session is open.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the table's connection.
 * @param namespace Path of the table's namespace.
 * @param table Name of the table.
 */
async function openTable(
  editorId: number,
  connectionId: number,
  namespace: Namespace,
  table: string,
): Promise<void> {
  try {
    ;(await cellOn(editorId, connectionId))?.showTableWhenReady(namespace, table)
  } catch (failure) {
    report(failure)
  }
}

/**
 * Shows the content of a file of an allowed folder chosen in the navigator
 * of an editor, in that editor, as `openTable` does for a table.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the file's connection.
 * @param file File to read.
 */
async function openFile(
  editorId: number,
  connectionId: number,
  file: NavigatorFile,
): Promise<void> {
  try {
    ;(await cellOn(editorId, connectionId))?.showFileWhenReady(file)
  } catch (failure) {
    report(failure)
  }
}

/**
 * Writes the operations on an index chosen in the navigator of an editor, in
 * that editor, as `openTable` does for a table.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the index's connection.
 * @param namespace Path of the table's namespace.
 * @param table Name of the table.
 * @param index Name of the index.
 */
async function writeIndexOperations(
  editorId: number,
  connectionId: number,
  namespace: Namespace,
  table: string,
  index: string,
): Promise<void> {
  try {
    ;(await cellOn(editorId, connectionId))?.writeIndexOperationsWhenReady(namespace, table, index)
  } catch (failure) {
    report(failure)
  }
}

/**
 * Makes a namespace chosen in the navigator of an editor the current one of
 * its session (like `USE`): a database, a catalog (its default schema) or a
 * schema. A namespace of another source first gives this connection to the
 * editor. A session that opens for it (other source, or closed session)
 * opens on this namespace at once: the navigator never shows the
 * connection's namespace in between.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the namespace's connection.
 * @param namespace Path of the namespace.
 */
async function useDatabase(
  editorId: number,
  connectionId: number,
  namespace: Namespace,
): Promise<void> {
  try {
    if ((await connectEditor(editorId, connectionId, namespace)) === 'keeps') {
      views.get(editorId)?.changeNamespaceWhenReady(namespace)
    }
  } catch (failure) {
    report(failure)
  }
}

/**
 * Closes the session of an editor ("Déconnecter" of its navigator), after a
 * confirmation if its transaction is open.
 *
 * @param editorId Id of the editor.
 */
async function disconnect(editorId: number): Promise<void> {
  if (await mayEnd(editorId, 'disconnect')) {
    await views.get(editorId)?.disconnect()
  }
}

/**
 * Closes a document, after a confirmation if a transaction is open on a
 * session of its own.
 *
 * @param id Id of the document.
 */
async function closeDocument(id: number): Promise<void> {
  const kind = documents.find(id)?.kind === 'notebook' ? 'close_notebook' : 'close'
  if (await mayEnd(id, kind)) {
    await documents.close(id).catch(report)
  }
}

/**
 * Chooses a source, in the navigator of an editor, as its connection.
 *
 * @param editorId Id of the editor.
 * @param connectionId Id of the connection.
 */
function selectSource(editorId: number, connectionId: number): void {
  connectEditor(editorId, connectionId).catch(report)
}
</script>

<template>
  <div class="flex h-full flex-col">
    <top-bar />
    <!--
      Each panel of the splitters has an id of its own: the line that
      resizes it names it (`controls`, `aria-controls`).
    -->
    <tabs-root
      v-model="activeTab"
      :unmount-on-hide="false"
      as="main"
      class="flex min-h-0 min-w-0 flex-1 flex-col"
    >
      <div v-if="documentsError" class="flex flex-col px-4 pt-3">
        <ui-message tone="error" :message="documentsError" @close="documentsError = null" />
      </div>
      <document-tab-bar @close="closeDocument" />
      <library-dialog v-if="libraryLoaded" />
      <tabs-content
        v-for="editor in editors.editors"
        :key="editor.id"
        :value="editor.id"
        class="flex min-h-0 min-w-0 flex-1"
      >
        <editor-activity-bar :editor-id="editor.id" :active="editor.id === documents.activeId" />
        <split-group direction="vertical" class="min-w-0 flex-1">
          <split-panel
            :id="`columns-panel-${editor.id}`"
            fill
            min-size="var(--editors-min-height)"
            class="flex"
          >
            <split-group direction="horizontal" class="min-w-0 flex-1">
              <split-panel
                :id="`navigator-panel-${editor.id}`"
                :size="panelsOf(editor.id).navigator.size"
                :folded="!panelsOf(editor.id).navigator.open"
                default-size="var(--side-panel-width)"
                min-size="var(--side-panel-min-width)"
                folded-size="0px"
                class="flex"
                @update:size="(size: number | null) => (panelsOf(editor.id).navigator.size = size)"
                @update:folded="(folded: boolean) => (panelsOf(editor.id).navigator.open = !folded)"
              >
                <!-- Closed, the object navigator stays mounted: its tree keeps its state. -->
                <aside
                  v-show="panelsOf(editor.id).navigator.open"
                  class="flex min-w-0 flex-1 flex-col gap-4 px-4 pt-3 pb-4"
                >
                  <navigator-panel
                    :editor-id="editor.id"
                    :active="editor.id === documents.activeId"
                    :selected-id="editor.connectionId"
                    :current-namespace="namespaceOf(editor)"
                    :session-databases="sessionDatabasesOf(editor)"
                    :session-status="statusOf(editor)"
                    @open-table="
                      (connectionId, namespace, table) =>
                        openTable(editor.id, connectionId, namespace, table)
                    "
                    @open-file="(connectionId, file) => openFile(editor.id, connectionId, file)"
                    @index-operations="
                      (connectionId, namespace, table, index) =>
                        writeIndexOperations(editor.id, connectionId, namespace, table, index)
                    "
                    @select="(connectionId) => selectSource(editor.id, connectionId)"
                    @use-database="
                      (connectionId, namespace) => useDatabase(editor.id, connectionId, namespace)
                    "
                    @disconnect="disconnect(editor.id)"
                    @attach="
                      (schema, location, save) =>
                        views.get(editor.id)?.attachDatabase(schema, location, save)
                    "
                    @detach="(schema) => views.get(editor.id)?.detachDatabase(schema)"
                    @backup="
                      (schema, location) => views.get(editor.id)?.backupDatabase(schema, location)
                    "
                  />
                </aside>
              </split-panel>
              <split-handle
                v-if="panelsOf(editor.id).navigator.open"
                :controls="`navigator-panel-${editor.id}`"
                :tooltip="{
                  title: $t('app.resize.navigator.title'),
                  description: $t('app.resize.navigator.description'),
                }"
              />
              <!--
                    The padding of the sides is inside the panels of the views
                    (`EditorView`), which would cut a border set against their
                    edge, as is the gap under the editors' tabs. The padding of
                    the bottom is that of the last open panel of a view.
                  -->
              <split-panel
                :id="`view-panel-${editor.id}`"
                fill
                min-size="var(--editors-min-width)"
                class="flex flex-col"
                :class="{ 'items-center justify-center': !connectionOf(editor.connectionId) }"
              >
                <editor-view
                  v-if="connectionOf(editor.connectionId)"
                  :ref="
                    (view) =>
                      view
                        ? views.set(editor.id, view as InstanceType<typeof EditorView>)
                        : views.delete(editor.id)
                  "
                  :key="`${editor.connectionId}-${connections.versions[editor.connectionId!] ?? 0}-${attempts[editor.id] ?? 0}`"
                  :editor-id="editor.id"
                  :active="editor.id === documents.activeId"
                  :connection="connectionOf(editor.connectionId)!"
                  :opening-namespace="openingNamespaces[editor.id]"
                  :sql="editor.sql"
                  @update:sql="(sql) => editors.setSql(editor.id, sql)"
                  @namespace="(namespace) => (namespaces[editor.id] = namespace)"
                  @status="(status) => followStatus(editor.id, status)"
                  @transaction="(open) => (editors.transactions[editor.id] = open)"
                  @databases="(list) => (sessionDatabases[editor.id] = list)"
                  @progress="(progress) => (documents.progress[editor.id] = progress)"
                />
                <div v-else class="flex max-w-xs flex-col items-center gap-3 text-center">
                  <span class="flex rounded-full bg-surface-raised p-4">
                    <Database class="size-5 text-fg-secondary" />
                  </span>
                  <p class="text-balance text-fg-secondary">
                    {{ $t('app.no_source') }}
                  </p>
                </div>
              </split-panel>
              <split-handle
                v-if="panelsOf(editor.id).explorer.open"
                :controls="`explorer-panel-${editor.id}`"
                :tooltip="{
                  title: $t('app.resize.explorer.title'),
                  description: $t('app.resize.explorer.description'),
                }"
              />
              <split-panel
                :id="`explorer-panel-${editor.id}`"
                :size="panelsOf(editor.id).explorer.size"
                :folded="!panelsOf(editor.id).explorer.open"
                default-size="var(--side-panel-width)"
                min-size="var(--side-panel-min-width)"
                folded-size="0px"
                class="flex"
                @update:size="(size: number | null) => (panelsOf(editor.id).explorer.size = size)"
                @update:folded="(folded: boolean) => (panelsOf(editor.id).explorer.open = !folded)"
              >
                <aside
                  v-if="panelsOf(editor.id).explorer.open"
                  class="flex min-w-0 flex-1 flex-col px-4 pt-3 pb-4"
                >
                  <explorer-panel :document-id="editor.id" />
                </aside>
              </split-panel>
            </split-group>
          </split-panel>
          <split-handle
            v-if="panelsOf(editor.id).console.open"
            :controls="`console-panel-${editor.id}`"
            :grip="false"
            :tooltip="{
              title: $t('app.resize.console.title'),
              description: $t('app.resize.console.description'),
            }"
          />
          <split-panel
            :id="`console-panel-${editor.id}`"
            :size="panelsOf(editor.id).console.size"
            :folded="!panelsOf(editor.id).console.open"
            default-size="var(--console-height)"
            min-size="var(--console-min-height)"
            folded-size="0px"
            class="flex"
            @update:size="(size: number | null) => (panelsOf(editor.id).console.size = size)"
            @update:folded="(folded: boolean) => (panelsOf(editor.id).console.open = !folded)"
          >
            <section
              v-if="panelsOf(editor.id).console.open && editor.id === documents.activeId"
              class="flex min-h-0 min-w-0 flex-1 flex-col px-4 pt-1 pb-4"
            >
              <console-panel />
            </section>
          </split-panel>
        </split-group>
      </tabs-content>
      <tabs-content
        v-for="notebook in notebooks.notebooks"
        :key="notebook.id"
        :value="notebook.id"
        class="flex min-h-0 min-w-0 flex-1"
      >
        <notebook-view
          :notebook="notebook"
          :active="notebook.id === documents.activeId"
          @progress="(progress) => (documents.progress[notebook.id] = progress)"
          @transaction="(open) => (editors.transactions[notebook.id] = open)"
        />
      </tabs-content>
    </tabs-root>
  </div>
  <ui-toaster />
  <ui-dialog
    v-model:open="endingOpen"
    :title="ENDING_TEXTS[ending?.action ?? 'disconnect']().title"
    :description="$t('app.ending.description')"
  >
    <p class="text-fg-secondary">
      {{ $t('app.ending.text') }}
    </p>
    <template #footer>
      <div class="flex w-full justify-end gap-3">
        <ui-button :label="$t('app.ending.cancel')" @click="answerEnding(false)" />
        <ui-button
          :label="ENDING_TEXTS[ending?.action ?? 'disconnect']().confirm"
          variant="solid"
          tone="error"
          @click="answerEnding(true)"
        />
      </div>
    </template>
  </ui-dialog>
  <ui-tooltip />
</template>
