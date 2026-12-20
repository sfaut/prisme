import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ApiError } from '@/api/http'
import type { UpdateInfo } from '@/api/generated/UpdateInfo'
import type { UpdateSettings } from '@/api/generated/UpdateSettings'

import { ACTIVE_POLL_MS, IDLE_POLL_MS, RECONNECT_POLL_MS, useUpdateStore } from '../update'

const api = vi.hoisted(() => ({
  getUpdate: vi.fn<() => Promise<UpdateInfo>>(),
  checkUpdate: vi.fn<() => Promise<UpdateInfo>>(),
  downloadUpdate: vi.fn<() => Promise<UpdateInfo>>(),
  installUpdate: vi.fn<(force: boolean) => Promise<UpdateInfo>>(),
  revertUpdate: vi.fn<() => Promise<UpdateInfo>>(),
  getVersions: vi.fn<() => Promise<never[]>>(async () => []),
  getUpdateSettings: vi.fn<() => Promise<UpdateSettings>>(),
  putUpdateSettings: vi.fn<(settings: UpdateSettings) => Promise<UpdateSettings>>(),
}))
vi.mock('@/api/update', () => api)

/**
 * State of the updates for the version running and the phase given.
 *
 * @param current Version of the executable.
 * @param phase Phase of the installation.
 */
function state(current = '0.20.0', phase: UpdateInfo['install']['phase'] = 'idle'): UpdateInfo {
  return {
    enabled: true,
    current,
    platform: 'windows-x86_64',
    checked_at: 1,
    error: '',
    available: null,
    install: {
      phase,
      version: '',
      received: 0,
      total: 0,
      error: '',
      waiting: false,
      busy: { statements: 0, transactions: 0, exports: 0 },
      block: null,
      can_revert: false,
    },
  }
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.useFakeTimers()
  vi.clearAllMocks()
})

afterEach(() => {
  vi.useRealTimers()
})

describe('store of the updates', () => {
  it('reads the state at once, then every ten seconds when nothing runs', async () => {
    api.getUpdate.mockResolvedValue(state())
    const store = useUpdateStore()

    store.start()
    await vi.advanceTimersByTimeAsync(0)
    expect(api.getUpdate).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS)
    expect(api.getUpdate).toHaveBeenCalledTimes(2)
    store.stop()
  })

  it('reads faster while a download runs', async () => {
    api.getUpdate.mockResolvedValue(state('0.20.0', 'downloading'))
    const store = useUpdateStore()

    store.start()
    await vi.advanceTimersByTimeAsync(0)
    await vi.advanceTimersByTimeAsync(ACTIVE_POLL_MS * 4)

    expect(api.getUpdate.mock.calls.length).toBeGreaterThanOrEqual(5)
    store.stop()
  })

  it('shows the restart when the server goes away during an installation, then reloads on the new version', async () => {
    const reload = vi.fn<() => void>()
    vi.stubGlobal('location', { ...window.location, reload })
    api.getUpdate.mockResolvedValueOnce(state('0.20.0', 'installing'))
    const store = useUpdateStore()

    store.start()
    await vi.advanceTimersByTimeAsync(0)
    api.getUpdate.mockRejectedValue(new ApiError(0, { text: 'down', answer: null }))
    await vi.advanceTimersByTimeAsync(ACTIVE_POLL_MS)

    expect(store.restarting).toBe(true)

    api.getUpdate.mockResolvedValue(state('0.21.0'))
    await vi.advanceTimersByTimeAsync(RECONNECT_POLL_MS)

    expect(reload).toHaveBeenCalledTimes(1)
    store.stop()
    vi.unstubAllGlobals()
  })

  it('asks for the history of the versions only when the version has changed', async () => {
    api.getUpdate.mockResolvedValue(state('0.21.0'))
    api.getUpdateSettings.mockResolvedValue({
      check: true,
      mode: 'offer',
      ignored_version: '',
      seen_version: '0.20.0',
    })
    api.putUpdateSettings.mockImplementation(async (settings) => settings)
    const store = useUpdateStore()
    await store.refresh()

    expect(await store.announceVersion()).toBe(true)
    expect(api.putUpdateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ seen_version: '0.21.0' }),
    )
    expect(store.versionsRequested).toBe(true)
  })

  it('notes the first version without asking for the history', async () => {
    api.getUpdate.mockResolvedValue(state('0.21.0'))
    api.getUpdateSettings.mockResolvedValue({
      check: true,
      mode: 'offer',
      ignored_version: '',
      seen_version: '',
    })
    api.putUpdateSettings.mockImplementation(async (settings) => settings)
    const store = useUpdateStore()
    await store.refresh()

    expect(await store.announceVersion()).toBe(false)
    expect(store.versionsRequested).toBe(false)
  })
})
