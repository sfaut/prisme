import { describe, expect, it } from 'vitest'

import { after, quoted } from '@/api/messages'

import { MYSQL_CAPABILITIES, MYSQL_SOURCE } from '@/api/__tests__/capabilities'
import type { ForeignKeyInfo } from '@/api/generated/ForeignKeyInfo'
import { event, routine, schema, table, view } from '@/stores/__tests__/catalogFixtures'
import {
  type CatalogObject,
  type CatalogSchema,
  applyCatalogEvent,
  emptyCatalog,
} from '@/stores/catalog'

import {
  catalogNodes,
  databaseOfKey,
  displayedType,
  foreignKeyLabel,
  indexLabel,
  indexNote,
  locationsByName,
  placePill,
  quoteIfNeeded,
  referenceLabel,
  selectAllQuery,
  sourceNodes,
  triggerLabel,
  upperType,
} from '../navigatorNodes'

const catalog: CatalogSchema[] = [
  schema('shop', [
    table('orders', 1300, {
      table: 'orders',
      columns: [
        {
          name: 'id',
          column_type: 'int',
          nullable: false,
          key: 'PRI',
          auto_increment: true,
          comment: '',
        },
        {
          name: 'note',
          column_type: 'varchar(20)',
          nullable: true,
          key: '',
          auto_increment: false,
          comment: '',
        },
        {
          name: 'client_id',
          column_type: 'int(10)',
          nullable: false,
          key: 'MUL',
          auto_increment: false,
          comment: '',
        },
      ],
      indexes: [
        { name: 'PRIMARY', columns: ['id'], unique: true, comment: '' },
        { name: 'client_id', columns: ['client_id'], unique: false, comment: '' },
      ],
      foreign_keys: [
        {
          name: 'fk_client',
          columns: ['client_id'],
          referenced_schema: 'shop',
          referenced_table: 'clients',
          referenced_columns: ['id'],
        },
      ],
      triggers: [],
    }),
    table('pending', 0),
    view('v_orders'),
    routine('purge', 'procedure'),
    routine('total', 'function'),
    event('nettoyage', true),
    event('archive', false),
  ]),
  schema('pas_encore', null),
]

/**
 * Labels of the children of a node.
 */
function labels(node: { children?: { label: string }[] } | undefined): string[] {
  return node?.children?.map((child) => child.label) ?? []
}

describe('sourceNodes', () => {
  it('puts one root per source, its databases below', () => {
    const [first, second, never] = sourceNodes([
      {
        connectionId: 1,
        name: 'MariaDB Origen 2 (II)',
        engine: 'mysql' as const,
        locations: null,
        catalog: {
          schemas: catalog,
          source: null,
          done: true,
          errors: [],
          levelObjects: {},
        },
        receiving: false,
        chosen: true,
        currentNamespace: ['shop'],
        flavor: 'mariadb',
        version: '10.11.11-MariaDB',
        showSystemSchemas: true,
        databases: {},
      },
      {
        connectionId: 2,
        name: 'Origen 2',
        engine: 'mysql' as const,
        locations: null,
        catalog: { schemas: catalog, source: null, done: true, errors: [], levelObjects: {} },
        receiving: false,
        chosen: false,
        currentNamespace: null,
        flavor: 'mysql',
        version: null,
        showSystemSchemas: true,
        databases: {},
      },
      {
        connectionId: 3,
        name: 'Jamais lue',
        engine: 'mysql' as const,
        locations: null,
        catalog: undefined,
        receiving: false,
        chosen: false,
        currentNamespace: null,
        flavor: null,
        version: null,
        showSystemSchemas: true,
        databases: {},
      },
    ])
    expect([first?.label, second?.label, never?.label]).toEqual([
      'MariaDB Origen 2 (II)',
      'Origen 2',
      'Jamais lue',
    ])
    expect(labels(first)).toEqual(['shop', 'pas_encore'])
    // The source of the editor.
    expect([first?.chosen, second?.chosen, never?.chosen]).toEqual([true, false, false])
    expect(first?.children?.[0]?.current).toBe(true)
    expect(second?.children?.[0]?.current).toBe(false)
    expect(labels(never)).toEqual(['chargement…'])
    // Badge of the server's flavor, absent as long as it is unknown.
    expect([first?.badge, second?.badge, never?.badge]).toEqual(['mariadb', 'mysql', undefined])
    // Its tooltip names the server, with its version once known.
    expect([first?.badgeVersion, second?.badgeVersion, never?.badgeVersion]).toEqual([
      '10.11.11-MariaDB',
      null,
      undefined,
    ])
    // Same databases in two sources: distinct keys, and each node knows its connection.
    expect(first?.children?.[0]?.key).not.toBe(second?.children?.[0]?.key)
    expect(second?.children?.[0]?.children?.[0]?.children?.[0]?.connectionId).toBe(2)
  })
})

describe('system databases', () => {
  it('hides the system databases if the connection asks for it', () => {
    const schemas = ['information_schema', 'mysql', 'shop', 'sys'].map((name) =>
      schema(name, [], name !== 'shop'),
    )
    const source = (showSystemSchemas: boolean) => ({
      connectionId: 1,
      name: 'Origen 2',
      engine: 'mysql' as const,
      locations: null,
      catalog: { schemas, source: null, done: true, errors: [], levelObjects: {} },
      receiving: false,
      chosen: false,
      currentNamespace: null,
      flavor: null,
      version: null,
      showSystemSchemas,
      databases: {},
    })
    expect(labels(sourceNodes([source(false)])[0])).toEqual(['shop'])
    expect(labels(sourceNodes([source(true)])[0])).toEqual([
      'information_schema',
      'mysql',
      'shop',
      'sys',
    ])
  })
})

describe('receiving', () => {
  it('marks a source whose catalog is being received, without a note', () => {
    const source = (receiving: boolean) => ({
      connectionId: 1,
      name: 'Origen 2',
      engine: 'mysql' as const,
      locations: null,
      catalog: undefined,
      receiving,
      chosen: false,
      currentNamespace: null,
      flavor: null,
      version: null,
      showSystemSchemas: true,
      databases: {},
    })
    expect(sourceNodes([source(true)])[0]?.receiving).toBe(true)
    expect(sourceNodes([source(true)])[0]?.note).toBeUndefined()
    expect(sourceNodes([source(false)])[0]?.receiving).toBe(false)
  })
})

describe('placePill', () => {
  it('tells where each database held in files lies', () => {
    const locations = locationsByName([
      { alias: 'main', location: { scheme: 'memory', address: ':memory:' } },
      { alias: 'Ref', location: { scheme: 'https', address: 'https://example.org/ref.db' } },
      { alias: 'stats', location: { scheme: 'file', address: 'D:/data/stats.db' } },
      { alias: 'scratch', location: null },
    ])
    expect(
      ['main', 'ref', 'STATS', 'scratch', 'temp'].map((name) => placePill(locations, name)),
    ).toEqual(['memdb', 'https', 'file', 'memory', undefined])
    const [main, temp] = catalogNodes(
      1,
      [schema('main', []), schema('temp', [])],
      null,
      new Set(),
      null,
      locations,
    )
    expect([main?.pill, temp?.pill]).toEqual(['memdb', undefined])
    expect(catalogNodes(1, [schema('shop', [])])[0]?.pill).toBeUndefined()
  })
})

describe('catalogNodes', () => {
  it('shows each catalog of DuckDB, then its schemas, even a lone main', () => {
    const duckdb = {
      ...MYSQL_CAPABILITIES,
      attachments: true,
      namespace_levels: ['catalog' as const, 'schema' as const],
    }
    const inCatalog = (name: string, inner: string, objects: CatalogObject[]) => ({
      ...schema(inner, objects),
      namespace: [name, inner],
    })
    const keyOf = (referenced: string): ForeignKeyInfo => ({
      name: 'fk_client',
      columns: ['client_id'],
      referenced_schema: referenced,
      referenced_table: 'clients',
      referenced_columns: ['id'],
    })
    const orders = table('orders', 3, {
      table: 'orders',
      columns: [],
      indexes: [],
      foreign_keys: [keyOf('crm')],
      triggers: [],
    })
    const locations = locationsByName([
      { alias: 'shop', location: { scheme: 'file', address: 'D:/data/shop.duckdb' } },
      { alias: 'archive', location: { scheme: 'memory', address: '' } },
    ])
    const [shop, archive] = catalogNodes(
      1,
      [
        inCatalog('shop', 'main', [orders]),
        inCatalog('shop', 'crm', [
          table('clients', 1, {
            table: 'clients',
            columns: [],
            indexes: [],
            foreign_keys: [],
            triggers: [],
          }),
        ]),
        inCatalog('archive', 'main', []),
      ],
      ['shop', 'crm'],
      new Set(),
      duckdb,
      locations,
    )
    expect([shop?.label, labels(shop), archive?.label, labels(archive)]).toEqual([
      'shop',
      ['main', 'crm'],
      'archive',
      ['main'],
    ])
    // The catalog carries the database: its path, its level, its pill.
    expect([shop?.namespace, shop?.level, shop?.pill, archive?.pill]).toEqual([
      ['shop'],
      'catalog',
      'file',
      'memdb',
    ])
    const [main, crm] = shop?.children ?? []
    expect([main?.namespace, main?.level, main?.pill, main?.key]).toEqual([
      ['shop', 'main'],
      'schema',
      undefined,
      'schema:1/shop/main',
    ])
    // The current schema, and its catalog, in bold; both usable.
    expect([shop?.current, crm?.current, main?.current, archive?.current]).toEqual([
      true,
      true,
      false,
      false,
    ])
    expect([shop?.usable, crm?.usable]).toEqual([true, true])
    // A key references a schema of the catalog of its table.
    const clients = crm?.children?.[0]?.children?.[0]
    expect(labels(clients?.children?.find((node) => node.label.startsWith('Références')))).toEqual([
      'id ← main.orders.client_id',
    ])
  })

  it('shows the databases of PostgreSQL, the folders of each level after its children', () => {
    const postgresql = {
      ...MYSQL_CAPABILITIES,
      reopened_levels: 1,
      namespace_levels: ['database' as const, 'schema' as const],
    }
    const object = (name: string, kind: CatalogObject['kind'], more = {}): CatalogObject => ({
      name,
      kind,
      rows: null,
      enabled: null,
      comment: '',
      details: null,
      ...more,
    })
    const details = (name: string) => ({
      table: name,
      columns: [],
      indexes: [],
      foreign_keys: [],
      triggers: [],
    })
    const sales = {
      ...schema('public', [
        { ...object('sales', 'partitioned_table'), details: details('sales') },
        {
          ...object('sales_2025', 'table', { parent: 'sales', rows: 10 }),
          details: details('sales_2025'),
        },
        {
          ...object('sales_2026', 'partitioned_table', { parent: 'sales' }),
          details: details('sales_2026'),
        },
        {
          ...object('sales_2026_q1', 'table', { parent: 'sales_2026', rows: 3 }),
          details: details('sales_2026_q1'),
        },
        { ...table('clients', 5), details: details('clients') },
        object('v_totals', 'materialized_view', { rows: 2 }),
      ]),
      namespace: ['shop', 'public'],
    }
    const [archive, shop, roles, tablespaces] = catalogNodes(
      1,
      [sales],
      ['shop', 'public'],
      new Set(),
      postgresql,
      null,
      {
        '': [
          object('archive', 'database', { comment: 'Old years' }),
          object('shop', 'database'),
          object('reader', 'role'),
          object('fast', 'tablespace'),
        ],
        shop: [
          object('plpgsql', 'extension', { extension: undefined }),
          object('audit', 'event_trigger', { enabled: false }),
        ],
      },
    )
    // The databases in the order of the server, then the folders of the server.
    expect([archive?.label, shop?.label, roles?.label, tablespaces?.label]).toEqual([
      'archive',
      'shop',
      'Rôles (1)',
      'Tablespaces (1)',
    ])
    expect(labels(roles)).toEqual(['reader'])
    expect(roles?.children?.[0]?.entry).toBe('role')
    // A database not read yet waits for its opening, its key telling which.
    expect([archive?.comment, labels(archive), archive?.key]).toEqual([
      'Old years',
      ['chargement…'],
      'schema:1/archive',
    ])
    expect(databaseOfKey(archive?.key ?? '')).toEqual({ connectionId: 1, database: 'archive' })
    expect(databaseOfKey('schema:1/shop/public')).toBeNull()
    // The schemas of a database, then the folders of the database.
    expect(labels(shop)).toEqual(['public', 'Extensions (1)', 'Déclencheurs d’événement (1)'])
    expect(labels(shop?.children?.[2])).toEqual(['audit · désactivé'])
    // A partition shows under its table only, on as many levels as it has.
    const publicNode = shop?.children?.[0]
    const tables = publicNode?.children?.find((node) => node.label.startsWith('Tables'))
    expect(labels(tables)).toEqual(['sales', 'clients'])
    expect(tables?.label).toBe('Tables (2)')
    const salesNode = tables?.children?.[0]
    expect(salesNode?.entry).toBe('partitioned-table')
    const partitions = salesNode?.children?.find((node) => node.label.startsWith('Partitions'))
    expect(labels(partitions)).toEqual(['sales_2025', 'sales_2026'])
    expect(partitions?.children?.[0]?.note).toBe('10')
    const deeper = partitions?.children?.[1]?.children?.find((node) =>
      node.label.startsWith('Partitions'),
    )
    expect(labels(deeper)).toEqual(['sales_2026_q1'])
    // A partitioned table has the folders of a table; a materialized view its estimate.
    expect(labels(salesNode).slice(0, 2)).toEqual(['Colonnes (0)', 'Index (0)'])
    const views = publicNode?.children?.find((node) => node.label.startsWith('Vues'))
    expect([views?.children?.[0]?.entry, views?.children?.[0]?.note]).toEqual([
      'materialized-view',
      '2',
    ])
  })

  it('puts the objects of a database by folder', () => {
    // Capabilities unknown: every folder.
    const [shop, pending] = catalogNodes(1, catalog)
    expect(labels(shop)).toEqual([
      'Tables (2)',
      'Vues (1)',
      'Dictionnaires (0)',
      'Procédures (1)',
      'Fonctions (1)',
      'Événements (2)',
      'Séquences (0)',
      'Macros (0)',
      'Types (0)',
    ])
    expect(labels(shop?.children?.[3])).toEqual(['purge'])
    expect(labels(shop?.children?.[5])).toEqual(['nettoyage', 'archive · désactivé'])
    expect(labels(pending)).toEqual(['chargement…'])
  })

  it('puts the sequences, the macros and the types of DuckDB in their folders', () => {
    const [sales] = catalogNodes(
      1,
      [
        schema('sales', [
          table('orders', 0),
          routine('ids', 'sequence'),
          routine('plus', 'macro'),
          routine('first', 'table_macro'),
          routine('mood', 'type'),
        ]),
      ],
      null,
      new Set(),
      {
        ...MYSQL_CAPABILITIES,
        object_kinds: ['table', 'view', 'system_table', 'sequence', 'macro', 'table_macro', 'type'],
      },
    )
    expect(labels(sales)).toEqual([
      'Tables (1)',
      'Vues (0)',
      'Séquences (1)',
      'Macros (2)',
      'Types (1)',
    ])
    const entries = sales?.children
      ?.slice(2)
      .flatMap((folder) =>
        (folder.children ?? []).map((node) => [node.label, node.entry, node.isLeaf]),
      )
    expect(entries).toEqual([
      ['ids', 'sequence', true],
      ['plus', 'macro', true],
      ['first', 'table-macro', true],
      ['mood', 'type', true],
    ])
  })

  it('follows the capabilities of the source: folders of its kinds, USE if it has one', () => {
    const [shop] = catalogNodes(1, catalog, null, new Set(), {
      ...MYSQL_CAPABILITIES,
      switch_namespace: false,
      object_kinds: ['table', 'view'],
    })
    expect(labels(shop)).toEqual(['Tables (2)', 'Vues (1)'])
    expect(shop?.usable).toBe(false)
    expect(catalogNodes(1, catalog, null, new Set(), MYSQL_CAPABILITIES)[0]?.usable).toBe(true)
  })

  it('shows a table of ClickHouse: its types, keys, projections and storage', () => {
    const column = (name: string, column_type: string, more = {}) => ({
      name,
      column_type,
      nullable: false,
      key: '',
      auto_increment: false,
      comment: '',
      ...more,
    })
    const details = {
      table: 'visits',
      columns: [
        column('page', 'LowCardinality(String)', { key: 'MUL' }),
        column('day', 'Date', {
          expression: { kind: 'materialized' as const, text: 'toDate(at)' },
        }),
        column('price', 'Nullable(Decimal(10, 2))', { nullable: true, codec: 'CODEC(ZSTD(1))' }),
        column('ip', 'IPv4', { ttl: 'at + toIntervalYear(10)' }),
      ],
      indexes: [
        {
          name: 'by_page',
          columns: ['(lower(page))'],
          unique: false,
          comment: '',
          method: 'set(100)',
          granularity: 4,
        },
      ],
      foreign_keys: [],
      triggers: [],
      storage: 'MergeTree',
      sorting_key: 'page, day',
      sparse_primary_key: 'page',
      projections: [{ name: 'by_day', definition: 'SELECT day, count() GROUP BY day' }],
    }
    const object = (name: string, kind: CatalogObject['kind']) => ({ ...table(name, null), kind })
    const [analytics, functions, roles] = catalogNodes(
      1,
      [schema('analytics', [table('visits', 3, details), object('countries', 'dictionary')])],
      null,
      new Set(),
      {
        ...MYSQL_CAPABILITIES,
        object_kinds: ['function', 'role', 'table', 'view', 'dictionary'],
        server_kinds: ['function'],
        foreign_keys: false,
        triggers: false,
        case_sensitive_types: true,
      },
      null,
      { '': [object('minutes_of', 'function'), object('reader', 'role')] },
    )
    // The functions are those of the server: no folder of the database.
    expect(labels(analytics)).toEqual(['Tables (1)', 'Vues (0)', 'Dictionnaires (1)'])
    expect([functions?.label, roles?.label]).toEqual(['Fonctions (1)', 'Rôles (1)'])
    const visits = analytics?.children?.[0]?.children?.[0]
    expect(labels(visits)).toEqual(['Colonnes (4)', 'Index (1)', 'Projections (1)', 'Stockage (3)'])
    const [columns, indexes, projections, storage] = visits?.children ?? []
    expect(labels(columns)).toEqual([
      'page LowCardinality(String)',
      'day Date MATERIALIZED toDate(at)',
      'price Nullable(Decimal(10, 2)) CODEC(ZSTD(1))',
      'ip IPv4 TTL at + toIntervalYear(10)',
    ])
    // The sparse primary key: in bold, without the icon of a unique key.
    const page = columns?.children?.[0]?.column
    expect([page?.indexed, page?.primaryKey]).toEqual([true, false])
    expect(columns?.children?.[1]?.column?.indexed).toBe(false)
    expect(labels(indexes)).toEqual(['by_page (lower(page))'])
    expect(indexes?.children?.[0]?.note).toBe('set(100) GRANULARITY 4')
    expect(labels(projections)).toEqual(['by_day SELECT day, count() GROUP BY day'])
    expect(labels(storage)).toEqual(['ENGINE MergeTree', 'PRIMARY KEY page', 'ORDER BY page, day'])
    expect(storage?.children?.[0]?.column?.nameWidth).toBe('PRIMARY KEY'.length)
  })

  it('notes the estimated row count of a table, not of a view', () => {
    const [tables, views] = catalogNodes(1, catalog)[0]?.children ?? []
    expect(tables?.children?.map((node) => node.note)).toEqual(['1,3 k', '0'])
    expect(views?.children?.[0]?.note).toBeUndefined()
  })

  it('carries the comment of each object', () => {
    const commented = <T extends object>(value: T, comment: string) => ({ ...value, comment })
    const details = {
      table: 't',
      columns: [
        commented(
          { name: 'id', column_type: 'int', nullable: false, key: 'PRI', auto_increment: true },
          'Identifier',
        ),
      ],
      indexes: [commented({ name: 'PRIMARY', columns: ['id'], unique: true }, 'Key')],
      foreign_keys: [],
      triggers: [commented({ name: 'tr', timing: 'AFTER', event: 'INSERT' }, 'Audit')],
    }
    const schemas: CatalogSchema[] = [
      commented(
        schema('shop', [
          commented(table('t', 1, details), 'Orders'),
          commented(view('v'), 'Open orders'),
          commented(routine('p', 'procedure'), 'Purge'),
          commented(event('e', true), 'Nightly'),
        ]),
        'Shop',
      ),
    ]
    const [shop] = catalogNodes(1, schemas)
    expect(shop?.comment).toBe('Shop')
    const [tables, views, , procedures, , events] = shop?.children ?? []
    const t = tables?.children?.[0]
    expect(t?.comment).toBe('Orders')
    expect(views?.children?.[0]?.comment).toBe('Open orders')
    expect(procedures?.children?.[0]?.comment).toBe('Purge')
    expect(events?.children?.[0]?.comment).toBe('Nightly')
    const [columns, indexes, , , triggers] = t?.children ?? []
    expect(columns?.children?.[0]?.comment).toBe('Identifier')
    expect(indexes?.children?.[0]?.comment).toBe('Key')
    expect(triggers?.children?.[0]?.comment).toBe('Audit')
  })

  it('sorts the tables of a folder by name, or by row count when chosen', () => {
    const schemas: CatalogSchema[] = [
      schema('shop', [table('a', 10), table('b', null), table('c', 500), table('d', 10)]),
    ]
    const byName = catalogNodes(1, schemas)[0]?.children?.[0]
    expect(byName?.tableSort).toBe('name')
    expect(byName?.children?.map((node) => node.table)).toEqual(['a', 'b', 'c', 'd'])

    const byRows = catalogNodes(1, schemas, null, new Set([byName!.key]))[0]?.children?.[0]
    expect(byRows?.tableSort).toBe('rows')
    // The largest first, ties by name, without an estimate last.
    expect(byRows?.children?.map((node) => node.table)).toEqual(['c', 'a', 'd', 'b'])
    expect(byRows?.key).toBe('folder:tables:1/shop')
  })

  it('gives no order to a folder of less than two tables', () => {
    const schemas: CatalogSchema[] = [schema('shop', [table('a', 10)])]
    expect(catalogNodes(1, schemas)[0]?.children?.[0]?.tableSort).toBeUndefined()
  })

  it('marks the current database', () => {
    const [shop, pending] = catalogNodes(1, catalog, ['shop'])
    expect(shop?.current).toBe(true)
    expect(pending?.current).toBe(false)
  })

  it('details a table, and shows what remains to be received', () => {
    const tables = catalogNodes(1, catalog)[0]?.children?.[0]
    const orders = tables?.children?.[0]
    expect(orders?.table).toBe('orders')
    expect(labels(orders)).toEqual([
      'Colonnes (3)',
      'Index (2)',
      'Clefs étrangères (1)',
      'Références (0)',
      'Déclencheurs (0)',
    ])
    expect(labels(orders?.children?.[0])).toEqual([
      'id INT AUTO_INCREMENT',
      'note VARCHAR(20) NULL',
      'client_id INT',
    ])
    expect(orders?.children?.[4]?.isLeaf).toBe(true)
    const columns = orders?.children?.[0]?.children ?? []
    expect(columns.map((node) => node.column?.primaryKey)).toEqual([true, false, false])
    expect(columns.map((node) => node.column?.foreignKey)).toEqual([false, false, true])
    expect(columns.map((node) => node.column?.indexed)).toEqual([true, false, true])
    // Alignment: the longest name (client_id).
    expect(columns.map((node) => node.column?.nameWidth)).toEqual([9, 9, 9])
    // An index designates its table and its name, not a table to show.
    const indexes = orders?.children?.[1]?.children ?? []
    expect(indexes.map((node) => node.index)).toEqual([
      { table: 'orders', name: 'PRIMARY' },
      { table: 'orders', name: 'client_id' },
    ])
    expect(indexes.map((node) => node.table)).toEqual([undefined, undefined])
    // The unique indexes, the primary key included, are shown in bold.
    expect(indexes.map((node) => node.unique)).toEqual([true, false])
    expect(labels(tables?.children?.[1])).toEqual(['chargement…'])
  })

  it('lists the foreign keys of every database that point to a table', () => {
    const key = (
      name: string,
      columns: string[],
      table: string,
      referenced: string[],
    ): ForeignKeyInfo => ({
      name,
      columns,
      referenced_schema: 'shop',
      referenced_table: table,
      referenced_columns: referenced,
    })
    const withKeys = (name: string, keys: ForeignKeyInfo[]): CatalogObject =>
      table(name, null, { table: name, columns: [], indexes: [], foreign_keys: keys, triggers: [] })
    const schemas: CatalogSchema[] = [
      schema('shop', [
        withKeys('address', [
          key('address_place', ['country', 'region_code'], 'customer', ['country', 'code']),
        ]),
        withKeys('customer', [key('customer_referrer', ['referrer_id'], 'customer', ['id'])]),
        withKeys('order', [key('order_customer', ['customer_id'], 'customer', ['id'])]),
      ]),
      schema('crm', [
        withKeys('contact', [key('contact_customer', ['customer_id'], 'customer', ['id'])]),
      ]),
      schema('pas_encore', null),
    ]
    const tables = catalogNodes(1, schemas)[0]?.children?.[0]?.children ?? []
    const folders = (name: string) => tables.find((node) => node.table === name)?.children ?? []
    expect(folders('customer')[3]?.label).toBe('Références (4)')
    expect(labels(folders('customer')[3])).toEqual([
      '(country, code) ← address (country, region_code)',
      'id ← crm.contact.customer_id',
      'id ← customer.referrer_id',
      'id ← order.customer_id',
    ])
    expect(folders('order')[3]?.label).toBe('Références (0)')
    expect(folders('order')[3]?.isLeaf).toBe(true)
  })

  it('puts the types in capitals, except the values of an enum', () => {
    expect(upperType('int unsigned')).toBe('INT UNSIGNED')
    expect(upperType("enum('a','B','it''s')")).toBe("ENUM('a','B','it''s')")
  })

  it('removes the display width of integers, and only it', () => {
    expect(displayedType('int(10) unsigned')).toBe('int unsigned')
    expect(displayedType('bigint(20)')).toBe('bigint')
    expect(displayedType('tinyint(1)')).toBe('tinyint')
    expect(displayedType('decimal(10,2)')).toBe('decimal(10,2)')
    expect(displayedType('varchar(50)')).toBe('varchar(50)')
    expect(displayedType('bit(1)')).toBe('bit(1)')
  })

  it('labels indexes, foreign keys and triggers', () => {
    expect(indexLabel({ name: 'PRIMARY', columns: ['id'], unique: true, comment: '' })).toBe(
      'PRIMARY (id)',
    )
    expect(indexLabel({ name: 'uq', columns: ['a', 'b'], unique: true, comment: '' })).toBe(
      'uq (a, b)',
    )
    expect(indexNote({ name: 'PRIMARY', columns: ['id'], unique: true, comment: '' })).toBe(
      'PRIMARY KEY',
    )
    expect(indexNote({ name: 'uq', columns: ['a', 'b'], unique: true, comment: '' })).toBe('UNIQUE')
    expect(indexNote({ name: 'idx', columns: ['a'], unique: false, comment: '' })).toBeUndefined()
    const key = {
      name: 'fk_customer',
      columns: ['customer_id'],
      referenced_schema: 'crm',
      referenced_table: 'customers',
      referenced_columns: ['id'],
    }
    expect(foreignKeyLabel('shop', key)).toBe('fk_customer (customer_id) → crm.customers (id)')
    expect(foreignKeyLabel('crm', key)).toBe('fk_customer (customer_id) → customers (id)')
    expect(
      triggerLabel({ name: 'orders_bi', timing: 'BEFORE', event: 'INSERT', comment: '' }),
    ).toBe('orders_bi · BEFORE INSERT')
  })

  it('labels a reference, a composite key and a reference of another database', () => {
    const reference = {
      schema: 'shop',
      table: 'address',
      key: {
        name: 'fk_address_place',
        columns: ['country', 'region_code'],
        referenced_schema: 'shop',
        referenced_table: 'customer',
        referenced_columns: ['country', 'code'],
      },
    }
    expect(referenceLabel('shop', reference)).toBe(
      '(country, code) ← address (country, region_code)',
    )
    expect(referenceLabel('crm', reference)).toBe(
      '(country, code) ← shop.address (country, region_code)',
    )
    const itself = {
      schema: 'shop',
      table: 'customer',
      key: {
        name: 'fk_referrer',
        columns: ['referrer_id'],
        referenced_schema: 'shop',
        referenced_table: 'customer',
        referenced_columns: ['id'],
      },
    }
    expect(referenceLabel('shop', itself)).toBe('id ← customer.referrer_id')
  })

  it('quotes the names in the content query', () => {
    expect(selectAllQuery(['ma base'], 'drôle`nom')).toBe(
      'SELECT ALL * FROM `ma base`.`drôle``nom`',
    )
    expect(selectAllQuery(['shop', 'main'], 'orders', true)).toBe(
      'SELECT ALL * FROM "shop"."main"."orders"',
    )
    // ANSI_QUOTES: double quotes, doubled in the name.
    expect(selectAllQuery(['ma base'], 'dit "x"', true)).toBe(
      'SELECT ALL * FROM "ma base"."dit ""x"""',
    )
  })

  it('quotes a name only when it is not a plain identifier or is a reserved word', () => {
    const reserved = new Set(['SELECT'])
    expect(quoteIfNeeded('created_at', false, reserved)).toBe('created_at')
    expect(quoteIfNeeded('créé', false, reserved)).toBe('créé')
    expect(quoteIfNeeded('a b', false, reserved)).toBe('`a b`')
    expect(quoteIfNeeded('1e5', false, reserved)).toBe('`1e5`')
    expect(quoteIfNeeded('select', false, reserved)).toBe('`select`')
    expect(quoteIfNeeded('select', true, reserved)).toBe('"select"')
  })
})

describe('applyCatalogEvent', () => {
  it('keeps the objects of the server and of a database apart from the schemas', () => {
    const state = emptyCatalog()
    applyCatalogEvent(state, {
      type: 'namespaces',
      source: MYSQL_SOURCE,
      namespaces: [{ namespace: ['shop', 'public'], system: false, comment: '' }],
    })
    const role = { name: 'reader', kind: 'role' as const, rows: null, enabled: null, comment: '' }
    const extension = { ...role, name: 'plpgsql', kind: 'extension' as const }
    applyCatalogEvent(state, { type: 'objects', namespace: [], objects: [role] })
    applyCatalogEvent(state, { type: 'objects', namespace: ['shop'], objects: [extension] })
    expect(state.levelObjects).toEqual({
      '': [{ ...role, details: null }],
      shop: [{ ...extension, details: null }],
    })
    expect(state.schemas[0]?.objects).toBeNull()
  })

  it('fills the catalog message by message', () => {
    const state = emptyCatalog()
    applyCatalogEvent(state, {
      type: 'namespaces',
      source: MYSQL_SOURCE,
      namespaces: [{ namespace: ['a'], system: false, comment: '' }],
    })
    expect(state.schemas).toEqual([schema('a', null)])
    expect(state.source).toEqual(MYSQL_SOURCE)

    applyCatalogEvent(state, {
      type: 'objects',
      namespace: ['a'],
      objects: [
        { name: 't', kind: 'table', rows: 0, enabled: null, comment: '' },
        { name: 'u', kind: 'table', rows: 0, enabled: null, comment: '' },
        // A procedure named as a table: the details of the table are not its own.
        { name: 't', kind: 'procedure', rows: null, enabled: null, comment: '' },
      ],
    })
    applyCatalogEvent(state, {
      type: 'details',
      namespace: ['a'],
      tables: [
        {
          table: 't',
          columns: [
            {
              name: 'id',
              column_type: 'int',
              nullable: false,
              key: '',
              auto_increment: false,
              comment: '',
            },
          ],
          indexes: [],
          foreign_keys: [],
          triggers: [],
        },
      ],
    })
    const [t, u, p] = state.schemas[0]?.objects ?? []
    expect(t?.details?.columns.map((column) => column.name)).toEqual(['id'])
    expect(u?.details?.columns).toEqual([])
    expect(p?.details).toBeNull()

    applyCatalogEvent(state, {
      type: 'error',
      message: '',
      detail: {
        code: 'catalog_unreadable',
        schema: 'shop',
        flavor: 'mysql',
        cause: {
          source: 'server',
          number: 1142,
          sqlstate: '42000',
          message: 'SELECT command denied',
        },
      },
    })
    applyCatalogEvent(state, { type: 'done' })
    expect(state.errors).toEqual([
      after(
        'Lecture du catalogue impossible (base « shop »).',
        quoted('Le serveur MySQL a répondu (erreur 1142, SQLSTATE 42000)', 'SELECT command denied'),
      ),
    ])
    expect(state.done).toBe(true)
  })
})
