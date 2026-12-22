/**
 * Kinds of data sources that a connection can reach, as the connections
 * manager offers them, grouped in families (database servers, files).
 *
 * The list states where Prisme is going: MySQL / MariaDB, PostgreSQL,
 * SQLite and DuckDB are supported today (`ready`), each served by its
 * engine. The other kinds show greyed out, marked "à venir", in the choice
 * of the type of a new connection.
 */

import {
  Braces,
  ChartNoAxesColumn,
  FileSpreadsheet,
  HardDrive,
  Layers,
  Server,
  Sheet,
} from '@lucide/vue'
import type { Component } from 'vue'

import type { Engine } from '@/api/generated/Engine'

import { i18n } from '@/i18n'

const t = i18n.global.t

/**
 * Key of a kind of source.
 */
export type SourceTypeKey =
  'mysql' | 'postgresql' | 'clickhouse' | 'sqlite' | 'duckdb' | 'csv' | 'excel' | 'json' | 'parquet'

/**
 * A kind of source.
 */
export interface SourceType {
  /**
   * Key of the kind.
   */
  key: SourceTypeKey
  /**
   * Name, as shown.
   */
  label: string
  /**
   * What it reaches, in a sentence.
   */
  description: string
  /**
   * Lucide icon of the kind.
   */
  icon: Component
  /**
   * Can a connection of this kind be created today?
   */
  ready: boolean
}

/**
 * Texts of the connection form of an engine, where they name its own
 * statements and objects.
 */
export interface ConnectionTexts {
  /**
   * What the field of the queries run on connection holds.
   */
  initDescription: string
  /**
   * Example of the field of the queries run on connection.
   */
  initPlaceholder: string
  /**
   * The system namespaces the navigator hides or shows.
   */
  systemNamespaces: string
  /**
   * What the refresh of the statistics of the files does, `null` for a
   * engine that has none (`FilesRules.statistics`).
   */
  statistics: string | null
  /**
   * Example of the location of a database held in files, `null` for a
   * server.
   */
  locationPlaceholder: string | null
  /**
   * Example of a connection URL of the engine, `null` for files.
   */
  urlPlaceholder: string | null
  /**
   * What the switch of the allowed folders limits: the statements of the
   * engine that reach files; `null` for a server.
   */
  filesAccess: string | null
}

/**
 * A kind of source that a connection can reach today, with its engine.
 */
export interface ReadySourceType extends SourceType {
  /**
   * Engine that serves it.
   */
  engine: Engine
  /**
   * Texts of its connection form.
   */
  connection: ConnectionTexts
}

/**
 * A family of kinds of sources.
 */
export interface SourceFamily {
  /**
   * Key of the family.
   */
  key: 'server' | 'file'
  /**
   * Name of the family in the list of the connections.
   */
  title: string
  /**
   * Name of the family in the choice of the type.
   */
  heading: string
  /**
   * Kinds of the family, in the order shown.
   */
  types: SourceType[]
  /**
   * Can a connection of the family be created today?
   */
  ready: boolean
}

/**
 * Texts of the connection form of MySQL and MariaDB.
 */
const MYSQL_TEXTS: ConnectionTexts = {
  get initDescription() {
    return t('connections.source.init_session')
  },
  initPlaceholder: "SET NAMES utf8mb4;\nSET SESSION sql_mode = 'ANSI_QUOTES';",
  systemNamespaces: 'information_schema, mysql, performance_schema, sys.',
  statistics: null,
  locationPlaceholder: null,
  get urlPlaceholder() {
    return t('connections.source.mysql.url_placeholder')
  },
  filesAccess: null,
}

/**
 * Kind of the MySQL and MariaDB connections, the only one supported: the
 * flavor is detected on connection.
 */
export const MYSQL: ReadySourceType = {
  key: 'mysql',
  label: 'MySQL / MariaDB',
  get description() {
    return t('connections.source.mysql.description')
  },
  icon: Server,
  ready: true,
  engine: 'mysql',
  connection: MYSQL_TEXTS,
}

/**
 * Kind of the PostgreSQL connections: a server, its database chosen in the
 * connection.
 */
export const POSTGRESQL: ReadySourceType = {
  key: 'postgresql',
  label: 'PostgreSQL',
  get description() {
    return t('connections.source.postgresql.description')
  },
  icon: Server,
  ready: true,
  engine: 'postgresql',
  connection: {
    get initDescription() {
      return t('connections.source.init_session')
    },
    initPlaceholder: "SET statement_timeout = '5min';",
    systemNamespaces: 'information_schema, pg_catalog, pg_toast.',
    statistics: null,
    locationPlaceholder: null,
    get urlPlaceholder() {
      return t('connections.source.postgresql.url_placeholder')
    },
    filesAccess: null,
  },
}

/**
 * Kind of the SQLite connections: a main database and those attached to it,
 * in files or in memory.
 */
export const SQLITE: ReadySourceType = {
  key: 'sqlite',
  label: 'SQLite',
  get description() {
    return t('connections.source.sqlite.description')
  },
  icon: HardDrive,
  ready: true,
  engine: 'sqlite',
  connection: {
    get initDescription() {
      return t('connections.source.sqlite.init')
    },
    initPlaceholder: 'PRAGMA foreign_keys = ON;',
    get systemNamespaces() {
      return t('connections.source.sqlite.system')
    },
    get statistics() {
      return t('connections.source.sqlite.statistics')
    },
    get locationPlaceholder() {
      return t('connections.source.sqlite.location_placeholder')
    },
    urlPlaceholder: null,
    get filesAccess() {
      return t('connections.source.sqlite.files_access')
    },
  },
}

/**
 * Kind of the DuckDB connections: a main database and those attached to it,
 * in files or in memory (`docs/ROADMAP-DUCKDB.md`).
 */
export const DUCKDB: ReadySourceType = {
  key: 'duckdb',
  label: 'DuckDB',
  get description() {
    return t('connections.source.duckdb.description')
  },
  icon: HardDrive,
  ready: true,
  engine: 'duckdb',
  connection: {
    get initDescription() {
      return t('connections.source.duckdb.init')
    },
    initPlaceholder: 'SET threads = 4;',
    get systemNamespaces() {
      return t('connections.source.duckdb.system')
    },
    statistics: null,
    get locationPlaceholder() {
      return t('connections.source.duckdb.location_placeholder')
    },
    urlPlaceholder: null,
    get filesAccess() {
      return t('connections.source.duckdb.files_access')
    },
  },
}

/**
 * Kind of the ClickHouse connections: a server, reached over HTTP. Its
 * engine serves it; the manager offers it once its form is drawn
 * (`docs/ROADMAP-CLICKHOUSE.md`, step 5).
 */
export const CLICKHOUSE: ReadySourceType = {
  key: 'clickhouse',
  label: 'ClickHouse',
  get description() {
    return t('connections.source.clickhouse.description')
  },
  icon: ChartNoAxesColumn,
  ready: false,
  engine: 'clickhouse',
  connection: {
    get initDescription() {
      return t('connections.source.init_session')
    },
    initPlaceholder: 'SET max_threads = 4;',
    systemNamespaces: 'INFORMATION_SCHEMA, information_schema, system.',
    statistics: null,
    locationPlaceholder: null,
    urlPlaceholder: null,
    filesAccess: null,
  },
}

/**
 * Kind of source of each engine: a new engine is forgotten nowhere.
 */
export const ENGINE_TYPES: Record<Engine, ReadySourceType> = {
  mysql: MYSQL,
  postgresql: POSTGRESQL,
  clickhouse: CLICKHOUSE,
  sqlite: SQLITE,
  duckdb: DUCKDB,
}

/**
 * Families of the kinds of sources, in the order shown.
 */
export const SOURCE_FAMILIES: SourceFamily[] = [
  {
    key: 'server',
    get title() {
      return t('connections.family.servers.title')
    },
    get heading() {
      return t('connections.family.servers.heading')
    },
    ready: true,
    types: [MYSQL, POSTGRESQL, CLICKHOUSE],
  },
  {
    key: 'file',
    get title() {
      return t('connections.family.files.title')
    },
    get heading() {
      return t('connections.family.files.heading')
    },
    ready: true,
    types: [
      SQLITE,
      DUCKDB,
      {
        key: 'csv',
        label: 'CSV',
        get description() {
          return t('connections.source.csv.description')
        },
        icon: FileSpreadsheet,
        ready: false,
      },
      {
        key: 'excel',
        label: 'Excel',
        get description() {
          return t('connections.source.excel.description')
        },
        icon: Sheet,
        ready: false,
      },
      {
        key: 'json',
        label: 'JSON',
        get description() {
          return t('connections.source.json.description')
        },
        icon: Braces,
        ready: false,
      },
      {
        key: 'parquet',
        label: 'Parquet',
        get description() {
          return t('connections.source.parquet.description')
        },
        icon: Layers,
        ready: false,
      },
    ],
  },
]
