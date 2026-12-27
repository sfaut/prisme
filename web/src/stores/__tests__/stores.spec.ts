import { createPinia, setActivePinia } from 'pinia'
import { MYSQL_SOURCE } from '@/api/__tests__/capabilities'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, isReactive } from 'vue'

import type { SettingsUpdate } from '@/api/generated/SettingsUpdate'

import { useCatalogStore } from '../catalog'
import { useConnectionsStore } from '../connections'
import { useSettingsStore } from '../settings'

vi.mock('@/api/connections', () => ({
  listConnections: async () => [
    {
      id: 7,
      name: 'prod',
      engine: 'mysql',
      settings: {
        family: 'server',
        host: 'db',
        port: 3306,
        username: 'root',
        database_name: '',
        tls_mode: 'prefer',
        tls_authority: '',
      },
      init_sql: '',
      session_timeout_minutes: 5,
      show_system_schemas: true,
      probe: null,
      created_at: '2026-10-12T20:00:00.000Z',
    },
  ],
  createConnection: async () => ({ id: 7 }),
  probeConnection: async () => ({
    flavor: 'mariadb',
    version: '11.4.2-MariaDB',
    ansi_quotes: false,
    no_backslash_escapes: false,
    oldest_supported: null,
  }),
  deleteConnection: async () => undefined,
  importDatabase: async (id: number, importing: { alias: string; path: string }) => ({
    id,
    imported: importing,
  }),
}))

vi.mock('@/api/navigator', () => ({
  streamCatalog: async (_id: number, onEvent: (event: unknown) => void) => {
    onEvent({
      type: 'namespaces',
      source: MYSQL_SOURCE,
      namespaces: ['app', 'logs'].map((name) => ({
        namespace: [name],
        system: false,
        comment: '',
      })),
    })
    onEvent({ type: 'done' })
  },
}))

vi.mock('@/api/settings', () => ({
  getSettings: async () => ({
    row_limit: 1000,
    row_limit_choices: [1000, 2000],
    read_only_session: true,
    history_retention_days: 30,
    debug_retention_days: 30,
    closed_editors_retention_days: 1,
    qualified_names: ['drop_table', 'truncate_table'],
    indent_size: 4,
    editor_save_ms: 1000,
    concat_max_bytes: 1000,
    pivot_refresh_ms: 1000,
    remote_connect_timeout_seconds: 10,
    remote_download_timeout_minutes: 5,
    remote_max_megabytes: 1000,
    remote_cache_days: 30,
    time_zone: '',
    zoned_text: 'session',
    language: '',
    notebook_sql_lines: 10,
    notebook_result_rows: 8,
    notebook_width_percent: 100,
    notebook_link_levels: 10,
    notebook_link_gap: 3,
    charts: { values: {}, palettes: [] },
  }),
  updateSettings: async (update: SettingsUpdate) => ({
    ...update,
    row_limit_choices: [1000, 2000],
  }),
}))

beforeEach(() => {
  setActivePinia(createPinia())
})

describe('connections', () => {
  it('selects the created connection', async () => {
    const store = useConnectionsStore()
    await store.create({
      name: 'prod',
      engine: 'mysql',
      settings: { family: 'server', host: 'db', port: 3306, username: 'root', password: 'x' },
    })
    expect(store.selectedId).toBe(7)
    expect(store.selected?.name).toBe('prod')
  })

  it('detects in the background the server of a connection never connected', async () => {
    const store = useConnectionsStore()
    await store.load()
    await vi.waitFor(() => expect(store.connections[0]?.probe?.flavor).toBe('mariadb'))
    expect(store.connections[0]?.probe?.version).toBe('11.4.2-MariaDB')
  })
})

describe('import', () => {
  it('imports a remote database, then has the connection read again', async () => {
    const store = useConnectionsStore()
    const changed = await store.importDatabase(7, 'ref', 'D:/data/ref.db')
    expect(changed).toEqual({ id: 7, imported: { alias: 'ref', path: 'D:/data/ref.db' } })
    // Its navigators read its catalog again, the list read anew.
    expect(store.versions[7]).toBe(1)
    expect(store.connections.map((connection) => connection.id)).toEqual([7])
  })
})

describe('deletion', () => {
  it('unselects the deleted connection', async () => {
    const store = useConnectionsStore()
    store.selectedId = 7
    await store.remove(7)
    expect(store.selectedId).toBeNull()
  })
})

describe('settings', () => {
  it('loads then changes the row limit', async () => {
    const store = useSettingsStore()
    await store.load()
    expect(store.settings?.row_limit).toBe(1000)
    await store.update({ row_limit: 2000 })
    expect(store.settings?.row_limit).toBe(2000)
  })

  it('keeps the settings not changed', async () => {
    const store = useSettingsStore()
    await store.load()
    await store.update({ history_retention_days: 90 })
    expect(store.settings?.history_retention_days).toBe(90)
    expect(store.settings?.debug_retention_days).toBe(30)
    expect(store.settings?.row_limit).toBe(1000)
    expect(store.settings?.read_only_session).toBe(true)
  })
})

describe('catalog', () => {
  it('keeps the catalog outside reactivity and signals its changes', async () => {
    const store = useCatalogStore()
    const names = computed(() => store.catalogOf(3)?.schemas.map((schema) => schema.name) ?? [])
    expect(names.value).toEqual([])
    await store.load(3)
    expect(names.value).toEqual(['app', 'logs'])
    expect(store.catalogOf(3)?.done).toBe(true)
    expect(isReactive(store.catalogOf(3))).toBe(false)
  })
})
