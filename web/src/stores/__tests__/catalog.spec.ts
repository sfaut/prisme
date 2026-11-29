import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { MYSQL_SOURCE } from '@/api/__tests__/capabilities'

import { useCatalogStore } from '../catalog'

/**
 * Databases the simulated server tells, one list per reading.
 */
let schemaNames: string[] = []

/**
 * Releases the reading that waits, `null` when none does.
 */
let release: (() => void) | null = null

/**
 * Number of readings started.
 */
let readings = 0

/**
 * Does the next reading fail?
 */
let failing = false

/**
 * Does the next reading wait for `release` before it ends?
 */
let held = false

vi.mock('@/api/navigator', () => ({
  streamCatalog: async (_connectionId: number, onEvent: (event: unknown) => void) => {
    readings++
    if (failing) {
      throw new Error('server unreachable')
    }
    onEvent({
      type: 'namespaces',
      source: MYSQL_SOURCE,
      namespaces: schemaNames.map((name) => ({ namespace: [name], system: false, comment: '' })),
    })
    if (held) {
      await new Promise<void>((resolve) => (release = resolve))
    }
    onEvent({ type: 'done' })
  },
}))

/**
 * Names of the databases of the catalog of a connection.
 */
function names(store: ReturnType<typeof useCatalogStore>, connectionId: number): string[] {
  return store.catalogOf(connectionId)?.schemas.map((schema) => schema.name) ?? []
}

beforeEach(() => {
  setActivePinia(createPinia())
  schemaNames = ['a']
  release = null
  readings = 0
  failing = false
  held = false
})

describe('catalog store, refresh', () => {
  it('keeps the old catalog on screen until the new one is complete', async () => {
    const store = useCatalogStore()
    await store.load(1)
    expect(names(store, 1)).toEqual(['a'])

    schemaNames = ['a', 'b']
    held = true
    const reading = store.refresh(1)
    await vi.waitFor(() => expect(release).not.toBeNull())
    // The new catalog already has its databases, the old one is still shown.
    expect(names(store, 1)).toEqual(['a'])

    release!()
    await reading
    expect(names(store, 1)).toEqual(['a', 'b'])
  })

  it('tells which connections are being read again, and only while they are', async () => {
    const store = useCatalogStore()
    await store.load(1)
    expect(store.rereading).toEqual([])

    held = true
    const reading = store.refresh(1)
    await vi.waitFor(() => expect(release).not.toBeNull())
    expect(store.rereading).toEqual([1])

    release!()
    await reading
    expect(store.rereading).toEqual([])
  })

  it('keeps the old catalog when the new reading fails', async () => {
    const store = useCatalogStore()
    await store.load(1)

    failing = true
    await store.refresh(1)
    expect(names(store, 1)).toEqual(['a'])
  })

  it('reads nothing for a connection never read', async () => {
    const store = useCatalogStore()
    await store.refresh(1)
    expect(readings).toBe(0)
    expect(store.catalogOf(1)).toBeUndefined()
  })

  it('reads once more a change that came during a reading, and no more', async () => {
    const store = useCatalogStore()
    await store.load(1)
    readings = 0

    held = true
    const first = store.refresh(1)
    await vi.waitFor(() => expect(release).not.toBeNull())
    // Two changes during the same reading ask for a single new one.
    void store.refresh(1)
    void store.refresh(1)
    schemaNames = ['a', 'b', 'c']
    const releaseFirst = release!
    release = null
    releaseFirst()
    await vi.waitFor(() => expect(release).not.toBeNull())
    held = false
    release!()
    await first
    expect(readings).toBe(2)
    expect(names(store, 1)).toEqual(['a', 'b', 'c'])
  })

  it('shows a first reading as it arrives', async () => {
    const store = useCatalogStore()
    held = true
    const reading = store.load(1)
    await vi.waitFor(() => expect(release).not.toBeNull())
    expect(names(store, 1)).toEqual(['a'])
    release!()
    await reading
  })
})
