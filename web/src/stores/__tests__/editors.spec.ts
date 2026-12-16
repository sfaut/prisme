import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { flatText } from '@/api/messages'

import { nextTick } from 'vue'

import type { Settings } from '@/api/generated/Settings'
import { syncFailure, syncState } from '@/api/sync'
import { toasts } from '@/components/ui/toasts'
import { DEFAULT_SAVE_DELAY_MS, useEditorsStore } from '../editors'
import { useEditorDisplaysStore } from '../editorDisplays'
import { useSettingsStore } from '../settings'

/**
 * Answers the next save with `status` (204 accepted, 500 refused).
 */
let saveStatus = 204

beforeEach(() => {
  setActivePinia(createPinia())
  saveStatus = 204
  vi.stubGlobal(
    'fetch',
    vi.fn(async (_path: string, init: RequestInit) => {
      if (init.method === 'POST') {
        return new Response(
          JSON.stringify({ id: 1, name: '', connection_id: null, sql: '', display: null }),
        )
      }
      if (saveStatus === 204) {
        return new Response(null, { status: 204 })
      }
      return new Response('{"error":"refused"}', { status: saveStatus })
    }),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('creation of an editor', () => {
  it('sends the namespace its session opens on, with its connection', async () => {
    const editors = useEditorsStore()
    await editors.create(3, ['ventes', 'public'])

    const [path, init] = vi.mocked(fetch).mock.calls[0]!
    expect(path).toBe('/api/editors')
    expect(JSON.parse(String(init?.body))).toEqual({
      connection_id: 3,
      namespace: ['ventes', 'public'],
    })
    expect(editors.active?.id).toBe(1)
  })
})

describe('synchronisation state of the editors', () => {
  // The shortest delay of the settings: the saves come within the wait of `vi.waitFor`.
  beforeEach(() => {
    useSettingsStore().settings = { editor_save_ms: 100 } as Settings
  })

  it('is writing after a change, then synced once the server has saved it', async () => {
    const editors = useEditorsStore()
    await editors.create(null)
    expect(syncState.value).toBe('synced')

    editors.setSql(1, 'SELECT 1')
    expect(syncState.value).toBe('writing')

    await vi.waitFor(() => expect(syncState.value).toBe('synced'))
  })

  it('is failed after a refused save, until a later save succeeds', async () => {
    const editors = useEditorsStore()
    await editors.create(null)

    saveStatus = 500
    editors.setSql(1, 'SELECT 1')
    await vi.waitFor(() => expect(syncState.value).toBe('failed'))

    saveStatus = 204
    editors.setSql(1, 'SELECT 2')
    await vi.waitFor(() => expect(syncState.value).toBe('synced'))
  })

  it('tells a refused save by a toast with its cause, once per series of failures', async () => {
    toasts.value = []
    const editors = useEditorsStore()
    await editors.create(null)
    editors.editors[0]!.name = 'Ventes'
    const refusal = 'Le serveur Prisme a refusé la requête (statut 500) :\n\n{"error":"refused"}'
    const titles = () => toasts.value.map((toast) => [toast.tone, flatText(toast.message)])

    saveStatus = 500
    editors.setSql(1, 'SELECT 1')
    await vi.waitFor(() => expect(syncState.value).toBe('failed'))
    expect(syncFailure.value && flatText(syncFailure.value)).toBe(refusal)
    const toast = [
      'error',
      `Échec de l’enregistrement de l’éditeur « Ventes » dans la base locale.\n\n${refusal}`,
    ]
    expect(titles()).toEqual([toast])

    // The same cause again: no new toast.
    editors.setSql(1, 'SELECT 2')
    await vi.waitFor(() => expect(vi.mocked(fetch).mock.calls.length).toBeGreaterThan(3))
    await vi.waitFor(() => expect(syncState.value).toBe('failed'))
    expect(titles()).toEqual([toast])

    // A save that succeeds ends the series: the next failure shows again.
    saveStatus = 204
    editors.setSql(1, 'SELECT 3')
    await vi.waitFor(() => expect(syncState.value).toBe('synced'))
    saveStatus = 500
    editors.setSql(1, 'SELECT 4')
    await vi.waitFor(() => expect(titles()).toEqual([toast, toast]))
  })
})

describe('delay before the save of the text', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  /**
   * Number of saves of the text of editor 1 sent so far.
   */
  function textSaves(): number {
    return vi
      .mocked(fetch)
      .mock.calls.filter(([path, init]) => path === '/api/editors/1' && init!.method === 'PUT')
      .length
  }

  /**
   * Tells whether the text is saved just after `delay`, and not before.
   *
   * @param delay Delay expected since the last change, in milliseconds.
   */
  async function savedAfter(delay: number): Promise<boolean> {
    const editors = useEditorsStore()
    await editors.create(null)
    vi.useFakeTimers()
    editors.setSql(1, 'SELECT 1')
    vi.advanceTimersByTime(delay - 1)
    const early = textSaves()
    vi.advanceTimersByTime(1)
    return early === 0 && textSaves() === 1
  }

  it('is the default delay of the server until the settings are read', async () => {
    expect(await savedAfter(DEFAULT_SAVE_DELAY_MS)).toBe(true)
  })

  it('is the delay of the settings of the user', async () => {
    useSettingsStore().settings = { editor_save_ms: 2500 } as Settings
    expect(await savedAfter(2500)).toBe(true)
  })
})

describe('closing an editor', () => {
  it('saves its display before closing, which keeps it for a reopening', async () => {
    const editors = useEditorsStore()
    await editors.create(null)
    useEditorDisplaysStore().displayOf(1).panels.navigator.size = 320
    await nextTick()

    await editors.close(1)

    const calls = vi.mocked(fetch).mock.calls.map(([path, init]) => `${init!.method} ${path}`)
    const saved = calls.indexOf('PUT /api/editors/1/display')
    expect(saved).toBeGreaterThanOrEqual(0)
    expect(saved).toBeLessThan(calls.indexOf('DELETE /api/editors/1'))
  })
})

describe('saves when the page closes', () => {
  it('sends the text waiting for its delay at once, outliving the page', async () => {
    const editors = useEditorsStore()
    await editors.create(null)

    editors.setSql(1, 'SELECT 3')
    window.dispatchEvent(new Event('pagehide'))

    expect(fetch).toHaveBeenLastCalledWith(
      '/api/editors/1',
      expect.objectContaining({ method: 'PUT', keepalive: true }),
    )
    await vi.waitFor(() => expect(syncState.value).toBe('synced'))
  })
})
