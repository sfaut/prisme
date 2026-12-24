/**
 * Nodes of the object navigator's tree.
 *
 * Structure of the tree (labels as displayed):
 *
 * ```text
 * source (connexion)
 * ├─ base             (un catalogue, puis ses schémas, pour DuckDB et PostgreSQL)
 * │  ├─ Tables (n)     ── table ─┬─ Colonnes (n)
 * │  │                           ├─ Index (n)
 * │  │                           ├─ Projections (n), Stockage (n)  (ClickHouse)
 * │  │                           ├─ Clefs étrangères (n)
 * │  │                           ├─ Références (n)
 * │  │                           ├─ Déclencheurs (n)
 * │  │                           └─ Partitions (n)  (PostgreSQL) ── table ── …
 * │  ├─ Vues (n)       ── vue ─── Colonnes (n)
 * │  ├─ Dictionnaires (n)  (ClickHouse) ── dictionnaire ─── Colonnes (n)
 * │  ├─ Procédures (n)
 * │  ├─ Fonctions (n)
 * │  ├─ Événements (n)
 * │  ├─ Séquences (n)  (DuckDB, PostgreSQL)
 * │  ├─ Macros (n)     (DuckDB: macros et macros de table)
 * │  └─ Types (n)      (DuckDB, PostgreSQL)
 * ├─ Fonctions (n)  (ClickHouse, après les bases)
 * ├─ Rôles (n), Tablespaces (n)   (PostgreSQL, ClickHouse: rôles, après les bases)
 * └─ Fichiers (n)     (DuckDB, SQLite: les dossiers autorisés, `fileNodes.ts`)
 *    └─ dossier ─┬─ sous-dossier ── …
 *                ├─ fichier ─── colonnes
 *                └─ base (un fichier de base, sans enfants)
 * ```
 *
 * The objects an engine defines above its schemas take folders after the
 * children of their level: the roles and tablespaces of the server after
 * its databases, the extensions and event triggers of a database after its
 * schemas (PostgreSQL). A partition shows only under its table, the folder
 * "Tables" counting the tables of the first level.
 *
 * A server that binds its database to its connection (PostgreSQL) lists its
 * databases among the objects of the server: each database other than the
 * one its catalog read shows "chargement…" until its line opens, which
 * reads its own catalog (`databaseOfKey`).
 *
 * A source of two levels of namespaces (DuckDB) shows each catalog, then
 * its schemas, always both, even for a catalog of one schema: the catalog
 * carries the database (its location, its attachment), the schema the
 * objects.
 *
 * Several sources sit side by side: each saved connection is a root of the
 * tree, and the keys of the nodes start with the id of their connection, to
 * stay unique from one source to the other.
 *
 * The tree is built from the catalog, even incomplete: a part not received
 * yet shows "chargement…" (loading). The tables of a "Tables" folder come
 * by name, or by row count, the largest first, as chosen for that folder.
 * The folder "Références" of a table turns around the foreign keys of the
 * databases received that point to it. The functions of this module do not
 * depend on the display.
 */

import type { Capabilities } from '@/api/generated/Capabilities'
import type { ColumnInfo } from '@/api/generated/ColumnInfo'
import type { Engine } from '@/api/generated/Engine'
import type { FileFormat } from '@/api/generated/FileFormat'
import type { Flavor } from '@/api/generated/Flavor'
import type { ForeignKeyInfo } from '@/api/generated/ForeignKeyInfo'
import type { IndexInfo } from '@/api/generated/IndexInfo'
import type { Location } from '@/api/generated/Location'
import type { Namespace } from '@/api/generated/Namespace'
import type { NamespaceLevel } from '@/api/generated/NamespaceLevel'
import { innerLevel } from '@/api/namespaceLevels'
import { i18n } from '@/i18n'
import type { ObjectKind } from '@/api/generated/ObjectKind'
import type { TableDetails } from '@/api/generated/TableDetails'
import type { TriggerInfo } from '@/api/generated/TriggerInfo'
import {
  type Catalog,
  type CatalogObject,
  type CatalogSchema,
  levelKey,
  relationsOf,
  sameNamespace,
} from '@/stores/catalog'
import type { TableSort } from '@/stores/navigator'
import { compactCount } from '@/utils/compactCount'

const t = i18n.global.t

/**
 * Place of a node: its connection and its namespace.
 */
export interface Place {
  /**
   * Id of the connection.
   */
  connectionId: number
  /**
   * Path of the namespace, the outermost level first: `["shop"]` for a
   * database of MySQL, `["shop"]` for a catalog of DuckDB and
   * `["shop", "main"]` for one of its schemas; empty for a source's node.
   */
  namespace: Namespace
}

/**
 * Innermost name of a path, the one the SQL qualifies the objects with;
 * empty for an empty path.
 *
 * @param namespace Path of a namespace.
 */
export function innermost(namespace: Namespace): string {
  return namespace[namespace.length - 1] ?? ''
}

/**
 * Where the databases of a source held in files lie, by schema in
 * lowercase (SQLite tells its schemas apart without their case); `null` for
 * a database private to its connection (`ATTACH ':memory:'`).
 */
export type DatabaseLocations = ReadonlyMap<string, Location | null>

/**
 * Locations of databases, by schema in lowercase.
 *
 * @param databases Databases, each with its alias and its location.
 */
export function locationsByName(
  databases: { alias: string; location: Location | null }[],
): DatabaseLocations {
  return new Map(databases.map(({ alias, location }) => [alias.toLowerCase(), location]))
}

/**
 * Pill of a database held in files: the protocol of its location, `memdb`
 * for a database in memory shared by the session, `memory` for one private
 * to its connection; `undefined` if its location is unknown (`temp`).
 *
 * @param locations Locations of the databases of the source.
 * @param schema Schema of the database.
 */
export function placePill(locations: DatabaseLocations, schema: string): string | undefined {
  const name = schema.toLowerCase()
  if (!locations.has(name)) {
    return undefined
  }
  const location = locations.get(name)!
  if (location === null) {
    return 'memory'
  }
  return location.scheme === 'memory' ? 'memdb' : location.scheme
}

/**
 * Data source, a root of the tree.
 */
export interface Source {
  /**
   * Id of the connection.
   */
  connectionId: number
  /**
   * Name of the connection, chosen by the user.
   */
  name: string
  /**
   * Engine of the connection, which gives the icon of its kind.
   */
  engine: Engine
  /**
   * Where its databases lie, for a source held in files; `null` for a
   * server.
   */
  locations: DatabaseLocations | null
  /**
   * Catalog of the connection, `undefined` if it was never read.
   */
  catalog: Catalog | undefined
  /**
   * Catalogs of the other databases of the server read so far, by name, for
   * an engine that binds its database to its connection; none otherwise.
   */
  databases: Record<string, Catalog>
  /**
   * Is its catalog being received (spinning circle in place of its icon)?
   */
  receiving: boolean
  /**
   * Is it the source of the editor, its chosen connection (shown in bold)?
   */
  chosen: boolean
  /**
   * Current namespace of this source's query session, `null` if none.
   */
  currentNamespace: Namespace | null
  /**
   * Flavor of the server (badge next to the name), `null` if still unknown.
   */
  flavor: Flavor | null
  /**
   * Version of the server (raw result of `SELECT VERSION()`), `null` if still unknown.
   */
  version: string | null
  /**
   * Are the namespaces provided by the source itself shown?
   */
  showSystemSchemas: boolean
}

/**
 * Nature of a catalog node that has no role, to choose its icon.
 */
export type EntryKind =
  | 'folder'
  | 'table'
  | 'view'
  | 'procedure'
  | 'function'
  | 'event'
  | 'sequence'
  | 'macro'
  | 'table-macro'
  | 'type'
  | 'partitioned-table'
  | 'materialized-view'
  | 'foreign-table'
  | 'dictionary'
  | 'role'
  | 'tablespace'
  | 'extension'
  | 'event-trigger'
  | 'column'
  | 'index'
  | 'projection'
  | 'storage'
  | 'foreign-key'
  | 'trigger'
  | 'file'
  | 'loading'

/**
 * Node of the tree, in the format expected by Reka UI's `TreeRoot`.
 */
export interface NavigatorNode extends Place {
  /**
   * Unique key in the tree.
   */
  key: string
  /**
   * Displayed text.
   */
  label: string
  /**
   * Leaf: nothing below.
   */
  isLeaf: boolean
  /**
   * Role of the nodes that can be acted on (menu, Ctrl+click): a source
   * (`source`) or a database (`database`).
   */
  role?: 'source' | 'database'
  /**
   * Nature of a catalog node without a role (folder, table, column...).
   */
  entry?: EntryKind
  /**
   * Table or view designated by the node, to show its content (Ctrl+click or the button of its line).
   */
  table?: string
  /**
   * Index designated by the node, to write the operations on it (Ctrl+click
   * or the button of its line): its table and its name.
   */
  index?: { table: string; name: string }
  /**
   * File of an allowed folder designated by the node, to read it (Ctrl+click
   * or the button of its line) or, for a database, to attach it (its menu).
   */
  file?: NavigatorFile
  /**
   * Sign after the label, with its tooltip: what the node cannot do
   * (`forbidden`, the files of a connection that lists no folder) or what
   * its reading lacks (`missing`, an extension not loaded).
   */
  marker?: { kind: 'forbidden' | 'missing'; title: string; description: string }
  /**
   * Children.
   */
  children?: NavigatorNode[]
  /**
   * Node that cannot be clicked ("chargement…").
   */
  disabled?: boolean
  /**
   * Current database of the query session (shown in bold).
   */
  current?: boolean
  /**
   * Can the session make this database its current one (`USE`)? Only on a
   * database node, of a source that changes its namespace.
   */
  usable?: boolean
  /**
   * Level of a database node's namespace, which names it (`base`, `schéma`).
   */
  level?: NamespaceLevel
  /**
   * Engine of a source node, which gives its icon.
   */
  engine?: Engine
  /**
   * Pill after the label of a database held in files: the protocol of its
   * location (`file`, `https`), `memdb` or `memory` (`placePill`).
   */
  pill?: string
  /**
   * Source of the editor, its chosen connection (shown in bold).
   */
  chosen?: boolean
  /**
   * Unique index, the primary key included (shown in bold).
   */
  unique?: boolean
  /**
   * Source whose catalog is being received: a spinning circle replaces its
   * icon.
   */
  receiving?: boolean
  /**
   * Badge shown after the label of a source: the flavor of its server
   * (`mysql`, `mariadb`).
   */
  badge?: Flavor
  /**
   * Version of the server of the badge, named in its tooltip; `null` if unknown.
   */
  badgeVersion?: string | null
  /**
   * Order of the tables, on a "Tables" folder of two tables or more: by name,
   * or by row count.
   */
  tableSort?: TableSort
  /**
   * Note shown after the label, smaller and lighter: `PRIMARY KEY` for the
   * primary key, `UNIQUE` for a unique index, the estimated row count of a
   * table (`345`, `1,3 k`).
   */
  note?: string
  /**
   * Comment the source keeps for the object (database, table, view, routine,
   * event, column, index, trigger), shown after its label and its note when
   * the navigator shows the comments; absent or empty if none.
   */
  comment?: string
  /**
   * For a column: what is needed to show it in two columns (name, detail),
   * aligned over all the columns of the table, and the keys that choose
   * its icon.
   */
  column?: {
    name: string
    /**
     * Type, nullability and auto-increment, in capitals (`VARCHAR(20) NULL`,
     * `INT AUTO_INCREMENT`).
     */
    details: string
    /**
     * Width of the names column, in characters: the longest name of the table.
     */
    nameWidth: number
    /**
     * The column is part of the primary key (its icon is a key).
     */
    primaryKey: boolean
    /**
     * The column is part of at least one index, primary key included
     * (shown in bold).
     */
    indexed: boolean
    /**
     * The column is part of a foreign key (its icon is a link, unless the
     * column is part of the primary key too).
     */
    foreignKey: boolean
  }
}

/**
 * File of an allowed folder, on its node.
 */
export interface NavigatorFile {
  /**
   * Absolute path of the file.
   */
  path: string
  /**
   * Its format, by the extension of its name.
   */
  format: FileFormat
  /**
   * Extension its engine lacks to read it, not loaded in the session;
   * `null` if none.
   */
  missingExtension: string | null
  /**
   * Statements that read it, written by its engine; none for a database.
   */
  reading: string[]
}

/**
 * Foreign key seen from the table it references.
 */
export interface Reference {
  /**
   * Database of the referencing table.
   */
  schema: string
  /**
   * Referencing table.
   */
  table: string
  /**
   * Foreign key of the referencing table.
   */
  key: ForeignKeyInfo
}

/**
 * Key of a source's node.
 *
 * @param connectionId Id of the connection.
 */
export function sourceKey(connectionId: number): string {
  return `source:${connectionId}`
}

/**
 * Database designated by the key of a database node (`schema:<id>/<name>`),
 * whose catalog its opening may read; `null` for another key.
 *
 * @param key Key of the node.
 */
export function databaseOfKey(key: string): { connectionId: number; database: string } | null {
  const found = /^schema:(\d+)\/([^/]*)$/.exec(key)
  return found === null ? null : { connectionId: Number(found[1]), database: found[2]! }
}

/**
 * Is a node that of a source, or under it? The keys of the nodes under a
 * source hold `:<connection>/` (`placeKey`).
 *
 * @param key Key of the node.
 * @param connectionId Id of the source's connection.
 */
export function belongsToSource(key: string, connectionId: number): boolean {
  return key === sourceKey(connectionId) || key.includes(`:${connectionId}/`)
}

/**
 * Roots of the tree: the nodes of the sources, their databases below. The
 * catalog of a source never read, or whose databases are not received yet,
 * shows "chargement…": it is read when the source is opened. A source whose
 * catalog is being received is marked so, for its icon.
 *
 * @param sources Sources, in display order.
 * @param tablesByRows Keys of the "Tables" folders sorted by row count.
 */
export function sourceNodes(
  sources: Source[],
  tablesByRows: ReadonlySet<string> = new Set(),
): NavigatorNode[] {
  return sources.map((source) => {
    const place = { connectionId: source.connectionId, namespace: [] }
    const key = sourceKey(source.connectionId)
    const catalog = source.catalog
    const read = [catalog, ...Object.values(source.databases)].filter(
      (item): item is Catalog => item !== undefined,
    )
    const schemas = read.flatMap((item) => item.schemas)
    // The objects of the levels above the schemas: those of the server from
    // the catalog of the connection, those of each database from its own.
    const levelObjects = Object.assign({}, ...read.map((item) => item.levelObjects).reverse())
    return {
      key,
      label: source.name,
      isLeaf: false,
      ...place,
      role: 'source' as const,
      engine: source.engine,
      chosen: source.chosen,
      receiving: source.receiving,
      badge: source.flavor ?? undefined,
      badgeVersion: source.flavor === null ? undefined : source.version,
      children:
        catalog === undefined || (!catalog.done && catalog.schemas.length === 0)
          ? [loadingNode(key, place)]
          : catalogNodes(
              source.connectionId,
              source.showSystemSchemas ? schemas : schemas.filter((schema) => !schema.system),
              source.currentNamespace,
              tablesByRows,
              catalog.source?.capabilities ?? null,
              source.locations,
              levelObjects,
            ),
    }
  })
}

/**
 * Tree of a source's catalog: one branch per database, or, for a source of
 * two levels (DuckDB, PostgreSQL), one per catalog and, below, one per
 * schema; then the folders of the objects of the server.
 *
 * @param connectionId Id of the connection.
 * @param schemas Catalog of the server, possibly incomplete.
 * @param currentNamespace
 *     Current namespace of the query session, `null` if none.
 * @param tablesByRows Keys of the "Tables" folders sorted by row count.
 * @param capabilities
 *     Capabilities of the source, which set the folders and the actions;
 *     `null` while unknown, everything offered.
 * @param locations
 *     Where the databases lie, for a source held in files; `null` for a
 *     server.
 * @param levelObjects
 *     Objects of the levels above the namespaces (`Catalog.levelObjects`):
 *     the databases, roles and tablespaces of the server, the extensions
 *     of each database.
 */
export function catalogNodes(
  connectionId: number,
  schemas: CatalogSchema[],
  currentNamespace: Namespace | null = null,
  tablesByRows: ReadonlySet<string> = new Set(),
  capabilities: Capabilities | null = null,
  locations: DatabaseLocations | null = null,
  levelObjects: Record<string, CatalogObject[]> = {},
): NavigatorNode[] {
  const references = referencesByTable(schemas)
  const levels = capabilities?.namespace_levels ?? []
  const nested = levels.length > 1
  const usable = capabilities?.switch_namespace ?? true
  const pillOf = (name: string) => (locations === null ? undefined : placePill(locations, name))
  const nodes = schemas.map((schema) => {
    const place = { connectionId, namespace: schema.namespace }
    const key = `schema:${placeKey(place)}`
    return {
      key,
      label: schema.name,
      isLeaf: false,
      ...place,
      role: 'database' as const,
      current: currentNamespace !== null && sameNamespace(schema.namespace, currentNamespace),
      usable,
      level: innerLevel(capabilities),
      pill: nested ? undefined : pillOf(schema.name),
      comment: schema.comment,
      children:
        schema.objects === null
          ? [loadingNode(key, place)]
          : schemaFolders(
              place,
              schema.objects,
              references.get(pathKey(schema.namespace)) ?? new Map(),
              tablesByRows,
              capabilities,
            ),
    }
  })
  const server = levelObjects[levelKey([])] ?? []
  const serverFolders = levelFolders({ connectionId, namespace: [] }, server)
  if (!nested) {
    return [...nodes, ...serverFolders]
  }
  // The schemas of each catalog, the catalogs in the order of the source,
  // then the databases the server lists whose catalog is not read yet.
  const catalogs = new Map<string, NavigatorNode[]>()
  for (const node of nodes) {
    const name = node.namespace[0] ?? ''
    catalogs.set(name, [...(catalogs.get(name) ?? []), node])
  }
  const listed = server.filter((object) => object.kind === 'database').map((object) => object.name)
  const names = listed.length === 0 ? [...catalogs.keys()] : listed
  for (const name of catalogs.keys()) {
    if (!names.includes(name)) {
      names.push(name)
    }
  }
  const databases = names.map((name) => {
    const place = { connectionId, namespace: [name] }
    const key = `schema:${placeKey(place)}`
    const children = catalogs.get(name)
    return {
      key,
      label: name,
      isLeaf: false,
      ...place,
      role: 'database' as const,
      current: currentNamespace !== null && currentNamespace[0] === name,
      usable,
      level: levels[0],
      pill: pillOf(name),
      comment: server.find((object) => object.kind === 'database' && object.name === name)?.comment,
      children:
        children === undefined
          ? [loadingNode(key, place)]
          : [...children, ...levelFolders(place, levelObjects[levelKey([name])] ?? [])],
    }
  })
  return [...databases, ...serverFolders]
}

/**
 * Folders of the objects an engine defines above its namespaces, in this
 * order, with their labels and the entry of their objects.
 */
const LEVEL_FOLDERS: { kind: ObjectKind; label: () => string; entry: EntryKind }[] = [
  { kind: 'function', label: () => t('navigator.folder.functions'), entry: 'function' },
  { kind: 'role', label: () => t('navigator.folder.roles'), entry: 'role' },
  { kind: 'tablespace', label: () => t('navigator.folder.tablespaces'), entry: 'tablespace' },
  { kind: 'extension', label: () => t('navigator.folder.extensions'), entry: 'extension' },
  {
    kind: 'event_trigger',
    label: () => t('navigator.folder.event_triggers'),
    entry: 'event-trigger',
  },
]

/**
 * Folders of the objects of the server or of a database (functions, roles,
 * tablespaces, extensions, event triggers), the non-empty ones only: they
 * follow the children of their level. A disabled event trigger says so.
 *
 * @param place Connection, and the database of its objects; empty for the
 *     server.
 * @param objects Objects of the level, of every kind.
 */
function levelFolders(place: Place, objects: CatalogObject[]): NavigatorNode[] {
  const base = placeKey(place)
  return LEVEL_FOLDERS.flatMap(({ kind, label, entry }) => {
    const items = objects.filter((object) => object.kind === kind)
    if (items.length === 0) {
      return []
    }
    return [
      folder(
        `${kind}:${base}`,
        label(),
        place,
        items.map((object) => ({
          key: `${kind}:${base}.${object.name}`,
          label:
            object.enabled === false
              ? t('navigator.node.disabled', { name: object.name })
              : object.name,
          isLeaf: true,
          entry,
          ...place,
          comment: object.comment,
        })),
      ),
    ]
  })
}

/**
 * Key of a path, for the maps of this module: its names joined by `/`.
 *
 * @param namespace Path of a namespace.
 */
function pathKey(namespace: Namespace): string {
  return namespace.join('/')
}

/**
 * Foreign keys of the databases received, by the table they reference: by
 * namespace (`pathKey`), then by table. A key references a namespace of the
 * same catalog as its table. Each list is sorted by the columns referenced,
 * then by database, table and columns of the referencing table.
 *
 * @param schemas Catalog of the server, possibly incomplete.
 */
function referencesByTable(schemas: CatalogSchema[]): Map<string, Map<string, Reference[]>> {
  const references = new Map<string, Map<string, Reference[]>>()
  for (const schema of schemas) {
    const outer = schema.namespace.slice(0, -1)
    for (const table of relationsOf(schema)) {
      for (const key of table.details?.foreign_keys ?? []) {
        const referenced = pathKey([...outer, key.referenced_schema])
        let tables = references.get(referenced)
        if (tables === undefined) {
          tables = new Map()
          references.set(referenced, tables)
        }
        let list = tables.get(key.referenced_table)
        if (list === undefined) {
          list = []
          tables.set(key.referenced_table, list)
        }
        list.push({ schema: schema.name, table: table.name, key })
      }
    }
  }
  for (const tables of references.values()) {
    for (const list of tables.values()) {
      list.sort(
        (a, b) =>
          compareNames(a.key.referenced_columns, b.key.referenced_columns) ||
          compareNames([a.schema, a.table], [b.schema, b.table]) ||
          compareNames(a.key.columns, b.key.columns),
      )
    }
  }
  return references
}

/**
 * Order of two lists of names: name by name, the shorter list first when one
 * starts the other.
 *
 * @param a First list.
 * @param b Second list.
 */
function compareNames(a: string[], b: string[]): number {
  for (let index = 0; index < Math.min(a.length, b.length); index++) {
    const [left, right] = [a[index]!, b[index]!]
    if (left !== right) {
      return left < right ? -1 : 1
    }
  }
  return a.length - b.length
}

/**
 * Start of the keys of a namespace's nodes: connection and path, which
 * gives `1/shop` for a database of MySQL, as before the paths.
 *
 * @param place Connection and namespace.
 */
function placeKey(place: Place): string {
  return `${place.connectionId}/${pathKey(place.namespace)}`
}

/**
 * Folder of a namespace.
 */
type Folder =
  | 'tables'
  | 'views'
  | 'dictionaries'
  | 'procedures'
  | 'functions'
  | 'events'
  | 'sequences'
  | 'macros'
  | 'types'

/**
 * Folder of a namespace that receives each kind of object: a new kind of an
 * engine gets its folder here, which the compiler asks for; `null` for a
 * kind the navigator does not show in a namespace. The kinds of PostgreSQL
 * share the folder of their family (`docs/roadmaps/POSTGRESQL.md`, decision
 * 50): partitioned and foreign tables with the tables, materialized views
 * with the views, aggregate and window functions with the functions. The
 * objects of the server and of a database have their folders after the
 * children of their level (`levelFolders`); the other kinds of a schema
 * wait for a later version (`docs/ideas/QUESTIONS.md`, section 3).
 */
const FOLDER_OF: Record<ObjectKind, Folder | null> = {
  table: 'tables',
  view: 'views',
  system_table: 'views',
  procedure: 'procedures',
  function: 'functions',
  event: 'events',
  sequence: 'sequences',
  macro: 'macros',
  table_macro: 'macros',
  type: 'types',
  database: null,
  role: null,
  tablespace: null,
  extension: null,
  event_trigger: null,
  publication: null,
  subscription: null,
  foreign_data_wrapper: null,
  foreign_server: null,
  user_mapping: null,
  language: null,
  cast: null,
  partitioned_table: 'tables',
  materialized_view: 'views',
  foreign_table: 'tables',
  aggregate: 'functions',
  window_function: 'functions',
  collation: null,
  operator: null,
  operator_class: null,
  operator_family: null,
  statistics: null,
  text_search_configuration: null,
  text_search_dictionary: null,
  text_search_parser: null,
  text_search_template: null,
  conversion: null,
  dictionary: 'dictionaries',
}

/**
 * Entry of an object listed by name only, without details (`leafNode`).
 */
const LEAF_ENTRY: Partial<Record<ObjectKind, EntryKind>> = {
  procedure: 'procedure',
  function: 'function',
  sequence: 'sequence',
  macro: 'macro',
  table_macro: 'table-macro',
  type: 'type',
}

/**
 * Folders of a namespace: tables, views, dictionaries, procedures,
 * functions, events, sequences, macros, types, those of the kinds of objects
 * that the source keeps in its namespaces only.
 *
 * @param place Connection and namespace.
 * @param objects Objects of the namespace.
 * @param references Foreign keys that reference the tables of the namespace, by table.
 * @param tablesByRows Keys of the "Tables" folders sorted by row count.
 * @param capabilities Capabilities of the source, `null` while unknown: every folder.
 */
function schemaFolders(
  place: Place,
  objects: CatalogObject[],
  references: Map<string, Reference[]>,
  tablesByRows: ReadonlySet<string>,
  capabilities: Capabilities | null,
): NavigatorNode[] {
  const base = placeKey(place)
  // A partition shows under its table only.
  const partitions = partitionsByTable(objects)
  const inFolder = (name: Folder) =>
    objects.filter((object) => FOLDER_OF[object.kind] === name && object.parent === undefined)
  const offered = (name: Folder) =>
    capabilities === null ||
    capabilities.object_kinds.some(
      (kind) => FOLDER_OF[kind] === name && !capabilities.server_kinds.includes(kind),
    )
  // An object of a namespace listed by its name alone: a routine, a
  // sequence, a macro, a type.
  const leafNode = (object: CatalogObject): NavigatorNode => ({
    key: `routine:${base}.${object.name}:${object.kind}`,
    label: object.name,
    isLeaf: true,
    entry: LEAF_ENTRY[object.kind] ?? 'function',
    ...place,
    comment: object.comment,
  })
  const eventNode = (event: CatalogObject): NavigatorNode => ({
    key: `event:${base}.${event.name}`,
    label:
      event.enabled === false ? t('navigator.node.disabled', { name: event.name }) : event.name,
    isLeaf: true,
    entry: 'event',
    ...place,
    comment: event.comment,
  })
  const folders: [Folder, NavigatorNode][] = [
    [
      'tables',
      tablesFolder(place, inFolder('tables'), references, tablesByRows, partitions, capabilities),
    ],
    [
      'views',
      folder(
        `views:${base}`,
        t('navigator.folder.views'),
        place,
        inFolder('views').map((view) => tableNode(place, view, [], partitions, capabilities)),
      ),
    ],
    [
      'dictionaries',
      folder(
        `dictionaries:${base}`,
        t('navigator.folder.dictionaries'),
        place,
        inFolder('dictionaries').map((dictionary) =>
          tableNode(place, dictionary, [], partitions, capabilities),
        ),
      ),
    ],
    [
      'procedures',
      folder(
        `procedures:${base}`,
        t('navigator.folder.procedures'),
        place,
        inFolder('procedures').map(leafNode),
      ),
    ],
    [
      'functions',
      folder(
        `functions:${base}`,
        t('navigator.folder.functions'),
        place,
        inFolder('functions').map(leafNode),
      ),
    ],
    [
      'events',
      folder(
        `events:${base}`,
        t('navigator.folder.events'),
        place,
        inFolder('events').map(eventNode),
      ),
    ],
    [
      'sequences',
      folder(
        `sequences:${base}`,
        t('navigator.folder.sequences'),
        place,
        inFolder('sequences').map(leafNode),
      ),
    ],
    [
      'macros',
      folder(
        `macros:${base}`,
        t('navigator.folder.macros'),
        place,
        inFolder('macros').map(leafNode),
      ),
    ],
    [
      'types',
      folder(`types:${base}`, t('navigator.folder.types'), place, inFolder('types').map(leafNode)),
    ],
  ]
  return folders.filter(([name]) => offered(name)).map(([, node]) => node)
}

/**
 * Partitions of the tables of a namespace, by the name of their table, in
 * the order received.
 *
 * @param objects Objects of the namespace.
 */
function partitionsByTable(objects: CatalogObject[]): Map<string, CatalogObject[]> {
  const partitions = new Map<string, CatalogObject[]>()
  for (const object of objects) {
    if (object.parent !== undefined) {
      partitions.set(object.parent, [...(partitions.get(object.parent) ?? []), object])
    }
  }
  return partitions
}

/**
 * Folder of the tables of a database (views apart), by name as received, or
 * by row count, the largest first, the tables without an estimate last, the
 * ties by name. A folder of two tables or more carries its order, which its
 * line lets change.
 *
 * @param place Connection and database.
 * @param tables Tables of the database, by name.
 * @param references Foreign keys that reference the tables of the database, by table.
 * @param tablesByRows Keys of the "Tables" folders sorted by row count.
 * @param partitions Partitions of the tables of the namespace, by table.
 * @param capabilities Capabilities of the source, `null` while unknown.
 */
function tablesFolder(
  place: Place,
  tables: CatalogObject[],
  references: Map<string, Reference[]>,
  tablesByRows: ReadonlySet<string>,
  partitions: Map<string, CatalogObject[]>,
  capabilities: Capabilities | null,
): NavigatorNode {
  const key = `tables:${placeKey(place)}`
  const sort: TableSort = tablesByRows.has(`folder:${key}`) ? 'rows' : 'name'
  // The sort is stable: equal counts keep the order of the names.
  const sorted = sort === 'rows' ? tables.sort((a, b) => (b.rows ?? -1) - (a.rows ?? -1)) : tables
  const node = folder(
    key,
    t('navigator.folder.tables'),
    place,
    sorted.map((table) =>
      tableNode(place, table, references.get(table.name) ?? [], partitions, capabilities),
    ),
  )
  return sorted.length < 2 ? node : { ...node, tableSort: sort }
}

/**
 * Entry of each kind of table or view, which gives its icon.
 */
const RELATION_ENTRY: Partial<Record<ObjectKind, EntryKind>> = {
  view: 'view',
  partitioned_table: 'partitioned-table',
  materialized_view: 'materialized-view',
  foreign_table: 'foreign-table',
  dictionary: 'dictionary',
}

/**
 * Node of a table or a view, with its detail folders. A table, or a
 * materialized view, shows as a note its row count estimated by the
 * server, in short form; a view has no estimate.
 *
 * @param place Connection and database.
 * @param table Table or view.
 * @param references Foreign keys that reference the table.
 * @param partitions Partitions of the tables of the namespace, by table.
 * @param capabilities Capabilities of the source, `null` while unknown.
 */
function tableNode(
  place: Place,
  table: CatalogObject,
  references: Reference[],
  partitions: Map<string, CatalogObject[]>,
  capabilities: Capabilities | null,
): NavigatorNode {
  const key = `table:${placeKey(place)}.${table.name}`
  const below = partitions.get(table.name) ?? []
  return {
    key,
    label:
      table.kind === 'system_table' ? t('navigator.node.system', { name: table.name }) : table.name,
    isLeaf: false,
    entry: RELATION_ENTRY[table.kind] ?? 'table',
    ...place,
    table: table.name,
    note:
      (table.kind === 'table' || table.kind === 'materialized_view') && table.rows !== null
        ? compactCount(table.rows)
        : undefined,
    comment: table.comment,
    children:
      table.details === null
        ? [loadingNode(key, place)]
        : [
            ...tableFolders(place, table.kind, table.details, references, capabilities),
            ...(below.length === 0
              ? []
              : [
                  folder(
                    `partitions:${placeKey(place)}.${table.name}`,
                    t('navigator.folder.partitions'),
                    place,
                    below.map((partition) =>
                      tableNode(place, partition, [], partitions, capabilities),
                    ),
                  ),
                ]),
          ],
  }
}

/**
 * Kinds of tables that have indexes, keys and triggers; the others (views,
 * dictionaries) only have their columns, and their storage.
 */
const TABLE_KINDS: readonly ObjectKind[] = ['table', 'partitioned_table', 'foreign_table']

/**
 * Detail folders of a table: columns, indexes, projections, foreign keys,
 * references, triggers, storage. The keys, the references and the triggers
 * are those of an engine that has them, the projections and the storage those
 * the engine tells of the table. A view only has its columns and its storage.
 *
 * @param place Connection and database.
 * @param kind Kind of the table.
 * @param details Details received from the server.
 * @param references Foreign keys that reference the table.
 * @param capabilities Capabilities of the source, `null` while unknown: every folder.
 */
function tableFolders(
  place: Place,
  kind: ObjectKind,
  details: TableDetails,
  references: Reference[],
  capabilities: Capabilities | null,
): NavigatorNode[] {
  const base = `${placeKey(place)}.${details.table}`
  const item = (entry: EntryKind, prefix: string, name: string, label: string): NavigatorNode => ({
    key: `${prefix}:${base}.${name}`,
    label,
    isLeaf: true,
    entry,
    ...place,
  })
  // A name and its text on one line, as a column and its type.
  const textItem = (entry: EntryKind, name: string, text: string, nameWidth: number) => ({
    ...item(entry, entry, name, `${name} ${text}`),
    column: {
      name,
      details: text,
      nameWidth,
      primaryKey: false,
      indexed: false,
      foreignKey: false,
    },
  })
  const foreignKeyColumns = new Set(details.foreign_keys.flatMap((key) => key.columns))
  const indexedColumns = new Set(details.indexes.flatMap((index) => index.columns))
  const nameWidth = Math.max(0, ...details.columns.map((column) => column.name.length))
  const columns = folder(
    `columns:${base}`,
    t('navigator.folder.columns'),
    place,
    details.columns.map((column) => {
      const foreignKey = foreignKeyColumns.has(column.name)
      const text = columnDetails(column, capabilities?.case_sensitive_types)
      return {
        ...item('column', 'column', column.name, `${column.name} ${text}`),
        comment: column.comment,
        column: {
          name: column.name,
          details: text,
          nameWidth,
          primaryKey: column.key === 'PRI',
          indexed: indexedColumns.has(column.name) || column.key !== '',
          foreignKey,
        },
      }
    }),
  )
  if (!TABLE_KINDS.includes(kind)) {
    return [columns, ...storageFolder(details, base, place, textItem)]
  }
  const projections = details.projections ?? []
  const projectionWidth = Math.max(0, ...projections.map((projection) => projection.name.length))
  const keys = capabilities?.foreign_keys ?? true
  return [
    columns,
    folder(
      `indexes:${base}`,
      t('navigator.folder.indexes'),
      place,
      details.indexes.map((index) => ({
        ...item('index', 'index', index.name, indexLabel(index)),
        note: indexNote(index),
        unique: index.unique,
        comment: index.comment,
        index: { table: details.table, name: index.name },
      })),
    ),
    ...(projections.length === 0
      ? []
      : [
          folder(
            `projections:${base}`,
            t('navigator.folder.projections'),
            place,
            projections.map(({ name, definition }) =>
              textItem('projection', name, definition, projectionWidth),
            ),
          ),
        ]),
    ...(keys
      ? [
          folder(
            `foreign-keys:${base}`,
            t('navigator.folder.foreign_keys'),
            place,
            details.foreign_keys.map((key) =>
              item('foreign-key', 'fk', key.name, foreignKeyLabel(innermost(place.namespace), key)),
            ),
          ),
          folder(
            `references:${base}`,
            t('navigator.folder.references'),
            place,
            references.map((reference) =>
              item(
                'foreign-key',
                'reference',
                `${reference.schema}.${reference.table}.${reference.key.name}`,
                referenceLabel(innermost(place.namespace), reference),
              ),
            ),
          ),
        ]
      : []),
    ...((capabilities?.triggers ?? true)
      ? [
          folder(
            `triggers:${base}`,
            t('navigator.folder.triggers'),
            place,
            details.triggers.map((trigger) => ({
              ...item('trigger', 'trigger', trigger.name, triggerLabel(trigger)),
              comment: trigger.comment,
            })),
          ),
        ]
      : []),
    ...storageFolder(details, base, place, textItem),
  ]
}

/**
 * Folder of the storage of a table, for an engine that tells it: its engine,
 * its partitioning, its keys and its expiry, each clause as written in a
 * `CREATE TABLE`.
 *
 * @param details Details received from the server.
 * @param base Start of the keys of the table's items.
 * @param place Connection and database.
 * @param textItem Makes the line of a name and its text.
 * @returns The folder, or nothing for an engine that does not tell the storage.
 */
function storageFolder(
  details: TableDetails,
  base: string,
  place: Place,
  textItem: (entry: EntryKind, name: string, text: string, nameWidth: number) => NavigatorNode,
): NavigatorNode[] {
  if (details.storage === undefined) {
    return []
  }
  const clauses: [string, string | undefined][] = [
    ['ENGINE', details.storage],
    ['PARTITION BY', details.partition_key],
    ['PRIMARY KEY', details.sparse_primary_key],
    ['ORDER BY', details.sorting_key],
    ['TTL', details.ttl],
  ]
  const told = clauses.flatMap(([name, text]) => (text === undefined ? [] : [{ name, text }]))
  const nameWidth = Math.max(...told.map((clause) => clause.name.length))
  return [
    folder(
      `storage:${base}`,
      t('navigator.folder.storage'),
      place,
      told.map(({ name, text }) => textItem('storage', name, text, nameWidth)),
    ),
  ]
}

/**
 * Folder with the number of its items in the label; an empty folder is a leaf.
 *
 * @param key Unique key of the folder.
 * @param label Name of the folder.
 * @param place Connection and database.
 * @param children Items of the folder.
 */
function folder(
  key: string,
  label: string,
  place: Place,
  children: NavigatorNode[],
): NavigatorNode {
  return {
    key: `folder:${key}`,
    label: `${label} (${children.length})`,
    isLeaf: children.length === 0,
    entry: 'folder',
    ...place,
    children,
  }
}

/**
 * Temporary node, shown under a part of the catalog not received yet.
 *
 * @param parent Key of the parent node.
 * @param place Connection and database.
 */
export function loadingNode(parent: string, place: Place): NavigatorNode {
  return {
    key: `${parent}:loading`,
    label: t('navigator.loading'),
    entry: 'loading',
    isLeaf: true,
    ...place,
    disabled: true,
  }
}

/**
 * Detail of a column, in capitals as in a `CREATE TABLE`: displayed type,
 * nullability and auto-increment (`VARCHAR(20) NULL`,
 * `INT AUTO_INCREMENT`), then the expression that gives its value, its
 * compression and its expiry, for an engine that tells them (`Date
 * MATERIALIZED toDate(at)`). The nullability is left to a type that says it
 * itself (`Nullable(Int32)`). The role in the indexes
 * (PRI, UNI, MUL) is not repeated: the indexed columns are in bold and the
 * indexes have their own folder.
 *
 * @param column Column.
 * @param typeAsWritten
 *     Does the case of the types count (`Capabilities.case_sensitive_types`)?
 *     The type is then shown as the engine writes it.
 */
export function columnDetails(column: ColumnInfo, typeAsWritten = false): string {
  const { column_type: type, expression } = column
  return [
    typeAsWritten ? type : upperType(displayedType(type)),
    column.nullable && !type.includes('Nullable(') ? 'NULL' : '',
    column.auto_increment ? 'AUTO_INCREMENT' : '',
    expression === undefined ? '' : `${expression.kind.toUpperCase()} ${expression.text}`.trimEnd(),
    column.codec ?? '',
    column.ttl === undefined ? '' : `TTL ${column.ttl}`,
  ]
    .filter(Boolean)
    .join(' ')
}

/**
 * Type in capitals, except the quoted values of an `enum` or a `set`, which
 * keep their case (`enum('a','B')` becomes `ENUM('a','B')`).
 *
 * @param columnType Type of the column.
 */
export function upperType(columnType: string): string {
  return columnType
    .split(/('(?:[^']|'')*')/)
    .map((part) => (part.startsWith("'") ? part : part.toUpperCase()))
    .join('')
}

/**
 * Displayed type of a column: without the display width of integers
 * (`int(10) unsigned` becomes `int unsigned`), which changes nothing to the
 * stored values. The precision of decimals (`decimal(10,2)`) and the size of
 * strings and bits are kept.
 *
 * @param columnType Whole type, as declared.
 */
export function displayedType(columnType: string): string {
  return columnType.replace(/^(tinyint|smallint|mediumint|int|integer|bigint)\(\d+\)/i, '$1')
}

/**
 * Label of an index: name and columns. A computed part comes in its own
 * parentheses (`IndexInfo.columns`), which those of the list replace when it
 * is alone.
 *
 * @param index Index.
 */
export function indexLabel(index: IndexInfo): string {
  const [first = '', ...others] = index.columns
  const parts = others.length === 0 ? first.replace(/^\((.*)\)$/s, '$1') : index.columns.join(', ')
  return `${index.name} (${parts})`
}

/**
 * Note of an index: `PRIMARY KEY` for the primary key (named `PRIMARY`),
 * `UNIQUE` for another unique index, the type and the granularity of an
 * index that skips blocks of rows (`set(100) GRANULARITY 4`), nothing
 * otherwise.
 *
 * @param index Index.
 */
export function indexNote(index: IndexInfo): string | undefined {
  if (index.name === 'PRIMARY') {
    return 'PRIMARY KEY'
  }
  if (index.granularity !== undefined) {
    return `${index.method ?? ''} GRANULARITY ${index.granularity}`.trimStart()
  }
  return index.unique ? 'UNIQUE' : undefined
}

/**
 * Label of a foreign key: name, columns, referenced table and columns.
 * The referenced database only appears if it differs from the table's.
 *
 * @param schema Name of the table's database.
 * @param key Foreign key.
 */
export function foreignKeyLabel(schema: string, key: ForeignKeyInfo): string {
  const target =
    key.referenced_schema === schema
      ? key.referenced_table
      : `${key.referenced_schema}.${key.referenced_table}`
  return `${key.name} (${key.columns.join(', ')}) → ${target} (${key.referenced_columns.join(', ')})`
}

/**
 * Label of a reference: the columns of the table it references, then the
 * table that references them and its columns. A single column reads
 * `id ← orders.customer_id`, a composite key
 * `(country, code) ← address (country, region_code)`. The database of the
 * referencing table only appears if it differs from the table's.
 *
 * @param schema Name of the table's database.
 * @param reference Foreign key that references the table.
 */
export function referenceLabel(schema: string, reference: Reference): string {
  const source =
    reference.schema === schema ? reference.table : `${reference.schema}.${reference.table}`
  const referenced = reference.key.referenced_columns.join(', ')
  const columns = reference.key.columns.join(', ')
  return reference.key.columns.length === 1
    ? `${referenced} ← ${source}.${columns}`
    : `(${referenced}) ← ${source} (${columns})`
}

/**
 * Label of a trigger: name, timing and event.
 *
 * @param trigger Trigger.
 */
export function triggerLabel(trigger: TriggerInfo): string {
  return `${trigger.name} · ${trigger.timing} ${trigger.event}`
}

/**
 * Query that shows the content of a table (`SELECT ALL`, quantifier written
 * out), with quoted names, qualified by the whole path of its namespace.
 *
 * @param namespace Path of the table's namespace.
 * @param table Name of the table.
 * @param ansiQuotes Is the `ANSI_QUOTES` mode active on the session?
 */
export function selectAllQuery(namespace: Namespace, table: string, ansiQuotes = false): string {
  const path = [...namespace, table].map((name) => quoteIdentifier(name, ansiQuotes))
  return `SELECT ALL * FROM ${path.join('.')}`
}

/**
 * Quotes a MySQL identifier: double quotes if the `ANSI_QUOTES` mode is
 * active, backticks otherwise; the delimiter present in the name is
 * doubled.
 *
 * @param name Identifier to quote.
 * @param ansiQuotes Is the `ANSI_QUOTES` mode active on the session?
 */
export function quoteIdentifier(name: string, ansiQuotes: boolean): string {
  const quote = ansiQuotes ? '"' : '`'
  return `${quote}${name.split(quote).join(quote + quote)}${quote}`
}

/**
 * Plain identifier, written without quotes: letters, digits, `_`, `$` and
 * the characters from U+00A1, not starting with a digit. MySQL and MariaDB
 * accept a leading digit, but read `123`, `1e5` or `0x1F` as numbers: such
 * names are quoted, as are the other names starting with a digit, which
 * quotes keep valid.
 */
const PLAIN_IDENTIFIER = /^[a-z_$\xa1-￿][\w$\xa1-￿]*$/i

/**
 * Plain identifier of a dialect whose names without quotes hold ASCII
 * letters only (`LexicalRules.unicode_names`).
 */
const ASCII_IDENTIFIER = /^[a-z_$][\w$]*$/i

/**
 * Writes a MySQL name, quoted only when needed: when it is not a plain
 * identifier, or when it is a reserved word of the server, whatever its case.
 *
 * @param name Name to write.
 * @param ansiQuotes Is the `ANSI_QUOTES` mode active on the session?
 * @param reserved Reserved words of the server, in capitals.
 * @param unicodeNames
 *     Does a name without quotes hold letters beyond ASCII
 *     (`LexicalRules.unicode_names`)?
 */
export function quoteIfNeeded(
  name: string,
  ansiQuotes: boolean,
  reserved: ReadonlySet<string>,
  unicodeNames = true,
): string {
  const plain = unicodeNames ? PLAIN_IDENTIFIER : ASCII_IDENTIFIER
  return plain.test(name) && !reserved.has(name.toUpperCase())
    ? name
    : quoteIdentifier(name, ansiQuotes)
}
