import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { flatText, plain } from '@/api/messages'

import { MYSQL_SOURCE } from '@/api/__tests__/capabilities'
import { useNamespacesStore } from '../namespaces'

/**
 * Answer of the server to the next reading: its status and its body.
 */
let answer: { status: number; body: unknown }

beforeEach(() => {
  setActivePinia(createPinia())
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => new Response(JSON.stringify(answer.body), { status: answer.status })),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('namespaces of the connections', () => {
  it('reads the namespaces of a connection, and keeps them through a failed reading', async () => {
    const store = useNamespacesStore()
    expect(store.of(1)).toBeUndefined()

    const shop = { namespace: ['shop'], system: false, comment: '' }
    answer = { status: 200, body: { source: MYSQL_SOURCE, namespaces: [shop] } }
    const reading = store.load(1)
    expect(store.of(1)?.loading).toBe(true)
    await reading
    expect(store.of(1)).toEqual({ list: [shop], loading: false, error: null })
    expect(vi.mocked(fetch).mock.calls[0]?.[0]).toBe('/api/connections/1/namespaces')

    answer = { status: 502, body: 'Connexion refusée' }
    await store.load(1)
    expect(store.of(1)?.list).toEqual([shop])
    expect(flatText(store.of(1)?.error ?? plain(''))).toContain('Connexion refusée')
  })
})
