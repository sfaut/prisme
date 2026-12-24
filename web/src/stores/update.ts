/**
 * Updates of Prisme: the version published after the executable, the
 * installation, the settings of the user and the history of the versions
 * (`docs/roadmaps/UPDATE.md`).
 *
 * The store asks the server for its state every `IDLE_POLL_MS`, as long as
 * the page is visible, and faster while a download or an installation runs.
 * The server answers from its memory: the checks of GitHub are its own
 * (once a day), never the page's. A server that stops answering after an
 * installation shows the restart, and the page reloads once the new version
 * answers.
 */

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { ApiError } from '@/api/http'
import { errorMessage } from '@/api/errorMessage'
import type { InstallPhase } from '@/api/generated/InstallPhase'
import type { UpdateInfo } from '@/api/generated/UpdateInfo'
import type { UpdateSettings } from '@/api/generated/UpdateSettings'
import type { VersionEntry } from '@/api/generated/VersionEntry'
import type { Message } from '@/api/messages'
import {
  checkUpdate,
  downloadUpdate,
  getUpdate,
  getUpdateSettings,
  getVersions,
  installUpdate,
  putUpdateSettings,
  revertUpdate,
} from '@/api/update'

/**
 * Time between two readings of the state, when nothing is running, in
 * milliseconds.
 */
export const IDLE_POLL_MS = 10_000

/**
 * Time between two readings while a download or an installation runs, in
 * milliseconds.
 */
export const ACTIVE_POLL_MS = 500

/**
 * Time between two tries to reach the server again, after it stopped
 * answering, in milliseconds.
 */
export const RECONNECT_POLL_MS = 1_000

/**
 * Phases during which the page follows the installation closely.
 */
const ACTIVE_PHASES: InstallPhase[] = ['downloading', 'installing', 'restarting']

export const useUpdateStore = defineStore('update', () => {
  /**
   * State read from the server, `null` before the first reading.
   */
  const info = ref<UpdateInfo | null>(null)

  /**
   * Settings of the update of the user, `null` before they are read.
   */
  const settings = ref<UpdateSettings | null>(null)

  /**
   * History of the versions, empty before it is read.
   */
  const versions = ref<VersionEntry[]>([])

  /**
   * Error of the last action, `null` if none.
   */
  const error = ref<Message | null>(null)

  /**
   * Is the popover of the update open?
   */
  const popoverOpen = ref(false)

  /**
   * Has the server stopped answering since it last did? The page then waits
   * for it to come back.
   */
  const disconnected = ref(false)

  /**
   * Is the history of the versions asked for? Raised by the code that opens
   * the preferences on it, lowered by the window.
   */
  const versionsRequested = ref(false)

  /**
   * The version that can replace this one, `null` if none.
   */
  const available = computed(() => info.value?.available ?? null)

  /**
   * Is a version to show to the user: newer, and not ignored?
   */
  const offered = computed(() => available.value !== null && !available.value.ignored)

  /**
   * Phase of the installation.
   */
  const phase = computed<InstallPhase>(() => info.value?.install.phase ?? 'idle')

  /**
   * Is a download or an installation running?
   */
  const active = computed(() => ACTIVE_PHASES.includes(phase.value))

  /**
   * Share of the download done, from 0 to 1.
   */
  const progress = computed(() => {
    const install = info.value?.install
    return install && install.total > 0 ? Math.min(1, install.received / install.total) : 0
  })

  /**
   * Does the page show that Prisme restarts? It does when the server announced it, or when it
   * stopped answering while an installation was running.
   */
  const restarting = computed(
    () => phase.value === 'restarting' || (disconnected.value && active.value),
  )

  /**
   * Is the polling started?
   */
  let timer: ReturnType<typeof setTimeout> | null = null
  let running = false

  /**
   * Reads the state of the updates. A server that does not answer starts the wait for
   * its return; one that answers again, with another version, reloads the page, which
   * would otherwise keep the interface of the old one.
   */
  async function refresh(): Promise<void> {
    try {
      const read = await getUpdate()
      const wasDisconnected = disconnected.value
      const known = info.value?.current
      info.value = read
      disconnected.value = false
      if (wasDisconnected) {
        if (known !== undefined && known !== read.current) {
          reload()
        }
      }
    } catch (failure) {
      if (failure instanceof ApiError && failure.status === 0 && info.value !== null) {
        disconnected.value = true
      }
    }
  }

  /**
   * Reloads the page, to load the interface of the version that now runs.
   */
  function reload(): void {
    window.location.reload()
  }

  /**
   * Asks the server to check for a newer version now.
   *
   * @returns Is a version to show to the user once the check is done?
   */
  async function check(): Promise<boolean> {
    error.value = null
    try {
      info.value = await checkUpdate()
    } catch (failure) {
      error.value = errorMessage(failure)
    }
    return offered.value
  }

  /**
   * Runs an action of the installation and keeps the state it answers.
   *
   * @param action Request of the action.
   */
  async function act(action: () => Promise<UpdateInfo>): Promise<void> {
    error.value = null
    try {
      info.value = await action()
    } catch (failure) {
      error.value = errorMessage(failure)
    }
  }

  /**
   * Starts the download of the newer version.
   */
  function download(): Promise<void> {
    return act(downloadUpdate)
  }

  /**
   * Installs the version downloaded.
   *
   * @param force Install although work is running.
   */
  function install(force = false): Promise<void> {
    return act(() => installUpdate(force))
  }

  /**
   * Goes back to the version before the last installation.
   */
  function revert(): Promise<void> {
    return act(revertUpdate)
  }

  /**
   * Reads the settings of the update of the user.
   */
  async function loadSettings(): Promise<void> {
    settings.value = await getUpdateSettings()
  }

  /**
   * Saves the settings of the update of the user.
   *
   * @param change New settings.
   */
  async function saveSettings(change: UpdateSettings): Promise<void> {
    settings.value = await putUpdateSettings(change)
    await refresh()
  }

  /**
   * Ignores the version available: the pill goes until a newer one is published.
   */
  async function ignore(): Promise<void> {
    const version = available.value?.version
    if (settings.value === null) {
      await loadSettings()
    }
    if (version === undefined || settings.value === null) {
      return
    }
    error.value = null
    try {
      await saveSettings({ ...settings.value, ignored_version: version })
      popoverOpen.value = false
    } catch (failure) {
      error.value = errorMessage(failure)
    }
  }

  /**
   * Notes the version that now runs as seen. When it differs from the one seen before (an update,
   * or a return to the previous version), asks for the history of the versions to be shown.
   *
   * @returns Has the version changed since the last time the user opened Prisme?
   */
  async function announceVersion(): Promise<boolean> {
    if (info.value === null) {
      return false
    }
    await loadSettings()
    const saved = settings.value
    const current = info.value.current
    if (saved === null || saved.seen_version === current) {
      return false
    }
    await saveSettings({ ...saved, seen_version: current })
    versionsRequested.value = saved.seen_version !== ''
    return versionsRequested.value
  }

  /**
   * Reads the history of the versions.
   */
  async function loadVersions(): Promise<void> {
    versions.value = await getVersions()
  }

  /**
   * Time to wait before the next reading of the state.
   */
  function delay(): number {
    if (disconnected.value) {
      return RECONNECT_POLL_MS
    }
    return active.value ? ACTIVE_POLL_MS : IDLE_POLL_MS
  }

  /**
   * Reads the state, then plans the next reading.
   */
  async function poll(): Promise<void> {
    if (!running) {
      return
    }
    if (!document.hidden || disconnected.value) {
      await refresh()
    }
    if (running) {
      timer = setTimeout(() => void poll(), delay())
    }
  }

  /**
   * Starts to follow the state of the updates; each reading also
   * runs when the page becomes visible again.
   */
  function start(): void {
    if (running) {
      return
    }
    running = true
    document.addEventListener('visibilitychange', onVisible)
    void poll()
  }

  /**
   * Stops following the state.
   */
  function stop(): void {
    running = false
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
    document.removeEventListener('visibilitychange', onVisible)
  }

  /**
   * The page shows again: reads the state at once.
   */
  function onVisible(): void {
    if (running && !document.hidden) {
      void refresh()
    }
  }

  return {
    info,
    settings,
    versions,
    error,
    popoverOpen,
    disconnected,
    versionsRequested,
    available,
    offered,
    phase,
    active,
    progress,
    restarting,
    refresh,
    check,
    download,
    install,
    revert,
    loadSettings,
    saveSettings,
    ignore,
    announceVersion,
    loadVersions,
    start,
    stop,
  }
})
