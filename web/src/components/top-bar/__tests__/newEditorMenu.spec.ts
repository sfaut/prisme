import { describe, expect, it, vi } from 'vitest'

import { plain } from '@/api/messages'

import { MYSQL_CAPABILITIES } from '@/api/__tests__/capabilities'
import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'
import type { NamespaceInfo } from '@/api/generated/NamespaceInfo'
import type { ConnectionNamespaces } from '@/stores/namespaces'
import { type NewEditorActions, newEditorItems } from '../newEditorMenu'

/**
 * Saved connection of an engine, its system namespaces hidden.
 *
 * @param id Id of the connection.
 * @param name Name of the connection.
 * @param engine Engine, which gives its capabilities.
 */
function connection(
  id: number,
  name: string,
  engine: ConnectionSummary['engine'],
): ConnectionSummary {
  const capabilities = {
    mysql: MYSQL_CAPABILITIES,
    postgresql: { ...MYSQL_CAPABILITIES, namespace_levels: ['database', 'schema'] },
    clickhouse: { ...MYSQL_CAPABILITIES, transactions: false },
    sqlite: { ...MYSQL_CAPABILITIES, switch_namespace: false, namespace_levels: ['schema'] },
    duckdb: { ...MYSQL_CAPABILITIES, namespace_levels: ['catalog', 'schema'] },
  }[engine] as ConnectionSummary['capabilities']
  return {
    id,
    name,
    engine,
    capabilities,
    settings: {
      family: 'server',
      host: 'db.lan',
      port: 3306,
      username: 'root',
      database_name: '',
      tls_mode: 'prefer',
      tls_authority: '',
    },
    init_sql: '',
    session_timeout_minutes: 5,
    show_system_schemas: false,
    probe: null,
    created_at: '2026-12-10T10:00:00.000Z',
  }
}

/**
 * Namespace of a source.
 *
 * @param path Path of the namespace.
 * @param system Is it a namespace of the system?
 */
function info(path: string[], system = false): NamespaceInfo {
  return { namespace: path, system, comment: '' }
}

/**
 * Actions of the page, the namespaces of each connection as given.
 *
 * @param read Namespaces read, by connection id.
 */
function actions(read: Record<number, ConnectionNamespaces> = {}): NewEditorActions {
  return {
    namespacesOf: (connectionId) => read[connectionId],
    loadNamespaces: vi.fn<(connectionId: number) => void>(),
    create: vi.fn<NewEditorActions['create']>(),
  }
}

describe('choices of "Nouveau ▸ Éditeur"', () => {
  it('opens an editor on a connection, and reads its namespaces when its submenu opens', () => {
    const page = actions()
    const [mysql, sqlite] = newEditorItems(
      [connection(1, 'Production', 'mysql'), connection(2, 'Ventes', 'sqlite')],
      page,
    )

    mysql!.onSelect!()
    expect(page.create).toHaveBeenCalledWith(1, [])
    mysql!.onOpen!()
    expect(page.loadNamespaces).toHaveBeenCalledWith(1)
    expect(mysql!.items?.map((item) => [item.label, item.disabled])).toEqual([
      ['Chargement…', true],
    ])

    // SQLite opens its sessions on its main schema only: no submenu.
    expect(sqlite!.items).toBeUndefined()
    expect(sqlite!.groups).toBeUndefined()
    expect(sqlite!.onOpen).toBeUndefined()
    sqlite!.onSelect!()
    expect(page.create).toHaveBeenLastCalledWith(2, [])
  })

  it('lists the databases of one level, without those of the system, each opening the editor on it', () => {
    const page = actions({
      1: {
        list: [info(['information_schema'], true), info(['shop']), info(['stock'])],
        loading: false,
        error: null,
      },
    })
    const [mysql] = newEditorItems([connection(1, 'Production', 'mysql')], page)

    expect(mysql!.items?.map((item) => item.label)).toEqual(['shop', 'stock'])
    mysql!.items![1]!.onSelect!()
    expect(page.create).toHaveBeenCalledWith(1, ['stock'])
  })

  it('gathers the schemas of two levels under their catalog', () => {
    const page = actions({
      3: {
        list: [
          info(['lake', 'main']),
          info(['lake', 'raw']),
          info(['memory', 'main']),
          info(['system', 'main'], true),
        ],
        loading: false,
        error: null,
      },
    })
    const [duckdb] = newEditorItems([connection(3, 'Lac', 'duckdb')], page)

    expect(
      duckdb!.groups?.map((group) => [group.label, group.items.map((item) => item.label)]),
    ).toEqual([
      ['lake', ['main', 'raw']],
      ['memory', ['main']],
    ])
    duckdb!.groups![0]!.items[1]!.onSelect!()
    expect(page.create).toHaveBeenCalledWith(3, ['lake', 'raw'])
  })

  it('tells the failure of the connection, or the absence of any namespace', () => {
    const failed = newEditorItems(
      [connection(1, 'Production', 'mysql')],
      actions({
        1: { list: null, loading: false, error: plain('Connexion refusée') },
      }),
    )[0]!
    expect(failed.items?.map((item) => [item.label, item.description, item.tone])).toEqual([
      ['Connexion impossible', 'Connexion refusée', 'error'],
    ])

    const empty = newEditorItems(
      [connection(1, 'Production', 'mysql')],
      actions({
        1: { list: [info(['mysql'], true)], loading: false, error: null },
      }),
    )[0]!
    expect(empty.items?.map((item) => [item.label, item.disabled])).toEqual([['Aucune base', true]])
  })
})
