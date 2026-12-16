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
  initDescription:
    'Réglages de la session exécutés à l’ouverture de chaque connexion, séparés par des « ; ».',
  initPlaceholder: "SET NAMES utf8mb4;\nSET SESSION sql_mode = 'ANSI_QUOTES';",
  systemNamespaces: 'information_schema, mysql, performance_schema, sys.',
  statistics: null,
  locationPlaceholder: null,
  urlPlaceholder: 'mysql://compte@hôte/base?ssl-mode=REQUIRED',
  filesAccess: null,
}

/**
 * Kind of the MySQL and MariaDB connections, the only one supported: the
 * flavor is detected on connection.
 */
export const MYSQL: ReadySourceType = {
  key: 'mysql',
  label: 'MySQL / MariaDB',
  description: 'Serveur MySQL ou MariaDB ; la variante se détecte à la connexion.',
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
  description: 'Serveur PostgreSQL.',
  icon: Server,
  ready: true,
  engine: 'postgresql',
  connection: {
    initDescription:
      'Réglages de la session exécutés à l’ouverture de chaque connexion, séparés par des « ; ».',
    initPlaceholder: "SET statement_timeout = '5min';",
    systemNamespaces: 'information_schema, pg_catalog, pg_toast.',
    statistics: null,
    locationPlaceholder: null,
    urlPlaceholder: 'postgresql://compte@hôte/base?sslmode=require',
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
  description:
    'Bases dans des fichiers .sqlite ou .db, lus par le serveur de Prisme, ou en mémoire.',
  icon: HardDrive,
  ready: true,
  engine: 'sqlite',
  connection: {
    initDescription: 'Pragmas exécutés à l’ouverture de chaque connexion, séparés par des « ; ».',
    initPlaceholder: 'PRAGMA foreign_keys = ON;',
    systemNamespaces: 'temp : les tables temporaires de la session.',
    statistics:
      'À l’ouverture de chaque session, Prisme lance PRAGMA optimize sur les fichiers : les tables qui en ont besoin sont analysées (ANALYZE), et le navigateur affiche leur nombre de lignes. Seules les statistiques sont écrites, même en session en lecture seule ; ni les bases en mémoire, ni les copies des bases distantes.',
    locationPlaceholder: 'D:\\data\\ventes.db',
    urlPlaceholder: null,
    filesAccess:
      'Les tables CSV (CREATE VIRTUAL TABLE … USING csv) et les ATTACH, écrits en SQL ou demandés au navigateur, n’atteignent que les fichiers de ces dossiers et les bases de la connexion.',
  },
}

/**
 * Kind of the DuckDB connections: a main database and those attached to it,
 * in files or in memory (`docs/ROADMAP-DUCKDB.md`).
 */
export const DUCKDB: ReadySourceType = {
  key: 'duckdb',
  label: 'DuckDB',
  description:
    'Bases dans des fichiers .duckdb, lus par le serveur de Prisme, ou en mémoire ; lit aussi CSV, Parquet et JSON.',
  icon: HardDrive,
  ready: true,
  engine: 'duckdb',
  connection: {
    initDescription: 'Réglages exécutés à l’ouverture de chaque connexion, séparés par des « ; ».',
    initPlaceholder: 'SET threads = 4;',
    systemNamespaces:
      'system, temp : les catalogues du moteur ; information_schema, pg_catalog : les schémas du système.',
    statistics: null,
    locationPlaceholder: 'D:\\data\\ventes.duckdb',
    urlPlaceholder: null,
    filesAccess:
      'Les lectures et écritures de fichiers (read_csv, read_parquet, COPY … TO, ATTACH…) n’atteignent que les fichiers de ces dossiers et les bases de la connexion. DuckDB fige ce réglage à son ouverture : un changement ferme les sessions de la connexion.',
  },
}

/**
 * Kind of source of each engine: a new engine is forgotten nowhere.
 */
export const ENGINE_TYPES: Record<Engine, ReadySourceType> = {
  mysql: MYSQL,
  postgresql: POSTGRESQL,
  sqlite: SQLITE,
  duckdb: DUCKDB,
}

/**
 * Families of the kinds of sources, in the order shown.
 */
export const SOURCE_FAMILIES: SourceFamily[] = [
  {
    key: 'server',
    title: 'Serveurs',
    heading: 'Serveurs de bases de données',
    ready: true,
    types: [
      MYSQL,
      POSTGRESQL,
      {
        key: 'clickhouse',
        label: 'ClickHouse',
        description: 'Serveur ClickHouse, base en colonnes.',
        icon: ChartNoAxesColumn,
        ready: false,
      },
    ],
  },
  {
    key: 'file',
    title: 'Fichiers',
    heading: 'Fichiers',
    ready: true,
    types: [
      SQLITE,
      DUCKDB,
      {
        key: 'csv',
        label: 'CSV',
        description: 'Texte délimité, lu entièrement comme texte.',
        icon: FileSpreadsheet,
        ready: false,
      },
      {
        key: 'excel',
        label: 'Excel',
        description: 'Classeur .xlsx ; une table par feuille.',
        icon: Sheet,
        ready: false,
      },
      {
        key: 'json',
        label: 'JSON',
        description: 'Tableau d’objets, ou JSON Lines.',
        icon: Braces,
        ready: false,
      },
      {
        key: 'parquet',
        label: 'Parquet',
        description: 'Fichier en colonnes.',
        icon: Layers,
        ready: false,
      },
    ],
  },
]
