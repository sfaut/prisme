/**
 * Kinds of write that the settings allow or not (`WriteKind`, classified by
 * the server in `crates/dialects/src/classify.rs`): their statement, for the
 * messages and the settings, their groups in the settings, and the tooltip
 * of each switch, built from the catalog of the statements under the
 * switches (`crates/dialects/write_kinds.yaml`, `GET /api/write-kinds`),
 * whose queries the server checks against its classification.
 */

import { FLAVORS } from './flavors'
import type { Flavor } from './generated/Flavor'
import type { WriteKind } from './generated/WriteKind'
import type { WriteKindStatement } from './generated/WriteKindStatement'
import { request } from './http'

/**
 * Statement of each kind, as the messages and the settings show it.
 */
export const WRITE_KIND_STATEMENTS: Record<WriteKind, string> = {
  insert: 'INSERT',
  update: 'UPDATE',
  delete: 'DELETE',
  truncate_table: 'TRUNCATE TABLE',
  create_table: 'CREATE TABLE',
  alter_table: 'ALTER TABLE',
  rename_table: 'RENAME TABLE',
  drop_table: 'DROP TABLE',
  create_temporary_table: 'CREATE TEMPORARY TABLE',
  alter_temporary_table: 'ALTER TABLE sur une table temporaire',
  rename_temporary_table: 'RENAME TABLE sur des tables temporaires',
  drop_temporary_table: 'DROP TEMPORARY TABLE',
  create_view: 'CREATE [OR REPLACE] VIEW',
  drop_view: 'DROP VIEW',
  create_function: 'CREATE FUNCTION',
  drop_function: 'DROP FUNCTION',
  create_procedure: 'CREATE PROCEDURE',
  drop_procedure: 'DROP PROCEDURE',
  call: 'CALL',
  create_event: 'CREATE EVENT',
  alter_event: 'ALTER EVENT',
  drop_event: 'DROP EVENT',
  create_trigger: 'CREATE TRIGGER',
  alter_trigger: 'ALTER TRIGGER',
  drop_trigger: 'DROP TRIGGER',
  create_schema: 'CREATE SCHEMA',
  alter_schema: 'ALTER SCHEMA',
  drop_schema: 'DROP SCHEMA',
  create_role: 'CREATE ROLE, CREATE USER',
  alter_role: 'ALTER ROLE, ALTER USER',
  grant: 'GRANT, REVOKE',
  drop_role: 'DROP ROLE, DROP USER',
  create_server: 'CREATE SERVER',
  alter_server: 'ALTER SERVER',
  drop_server: 'DROP SERVER',
  create_replication: 'CREATE PUBLICATION, CREATE SUBSCRIPTION',
  alter_replication: 'ALTER PUBLICATION, CHANGE REPLICATION SOURCE, START REPLICA',
  drop_replication: 'DROP PUBLICATION, PURGE BINARY LOGS',
  create_tablespace: 'CREATE TABLESPACE',
  alter_tablespace: 'ALTER TABLESPACE',
  drop_tablespace: 'DROP TABLESPACE',
  attach: 'ATTACH / DETACH',
  maintenance: 'VACUUM, REINDEX, ANALYZE, CHECKPOINT',
  file_write: 'COPY … TO, EXPORT DATABASE, SELECT … INTO OUTFILE',
  extensions: 'INSTALL, UPDATE EXTENSIONS, CREATE EXTENSION',
  persistent_secrets: 'CREATE / DROP PERSISTENT SECRET',
  security_settings: 'SET / RESET des réglages de sécurité',
  server_settings: 'SET GLOBAL, ALTER SYSTEM',
  sessions: 'KILL',
  server_control: 'SHUTDOWN, RESTART',
}

/**
 * Kinds that a read-only session still allows, under their switch
 * (`WriteKind::allowed_read_only`): `ATTACH` / `DETACH`, as a file attached
 * by a read-only connection is read-only too.
 */
export const READ_ONLY_KINDS: readonly WriteKind[] = ['attach']

/**
 * What the statements of a switch do not tell of it: its scope, its limits.
 * The statements it covers come from the catalog (`writeKindTooltip`).
 */
export const WRITE_KIND_REMARKS: Partial<Record<WriteKind, string>> = {
  insert: 'Tables temporaires comprises',
  update: 'Tables temporaires comprises',
  delete: 'Tables temporaires comprises',
  truncate_table: 'Tables temporaires comprises',
  create_table:
    'Les séquences, types, domaines, collations, conversions et objets de la recherche plein texte suivent les interrupteurs des tables, pour leur modification et leur suppression aussi',
  create_temporary_table:
    'Prisme suit les tables temporaires créées par la session, et celles du schéma temp de SQLite : les changements qui ne portent que sur elles relèvent de ce groupe, leurs données du groupe Données',
  drop_temporary_table: 'DROP TABLE quand toutes les tables nommées sont temporaires',
  call: 'Une procédure, ou une fonction de table (DuckDB), qui peut tout faire',
  create_schema: 'Les bases de MySQL et MariaDB sont leurs schémas',
  drop_schema: 'Supprime aussi tout ce que le schéma contient',
  grant: 'DROP OWNED (PostgreSQL) demande aussi le DROP de chaque sorte d’objet',
  server_settings: 'Réglages du serveur, pour toutes ses sessions',
  attach:
    'Pour la session, même en lecture seule. Un fichier nommé par un chemin absolu, ou :memory: ; une base attachée en lecture seule le reste.',
  maintenance: 'VACUUM INTO reste refusé',
  file_write:
    'Dans les dossiers autorisés de la connexion (DuckDB) ; sur le serveur, dans le dossier que permet secure_file_priv (MySQL, MariaDB) ; COPY … TO STDOUT et TO PROGRAM restent refusés (PostgreSQL)',
  extensions:
    "Pour DuckDB, depuis le dépôt officiel core ; aussi les fonctions d'extensions qui écrivent hors de DuckDB : postgres_execute, mysql_execute…",
  persistent_secrets:
    'Secrets gardés en clair par DuckDB dans le dossier de données. Les secrets temporaires restent libres.',
  security_settings:
    'Accès externe, dossiers autorisés, extensions, secrets, journaux, proxy. SET GLOBAL reste refusé.',
  sessions: 'Requêtes et sessions du serveur arrêtées',
}

/**
 * Group of kinds in the settings: the object, then the verb of each kind.
 * Its label names no engine, the settings being the same for every engine:
 * the tooltip of a kind names those it concerns (`writeKindTooltip`).
 */
export interface WriteKindGroup {
  /**
   * Object written: data, tables, views...
   */
  label: string
  /**
   * Kinds of the group, with their verb (`CREATE`, `DROP`...).
   */
  kinds: { kind: WriteKind; verb: string }[]
}

/**
 * Groups of the settings, in the order of the server (`WriteKind::ALL`).
 */
export const WRITE_KIND_GROUPS: WriteKindGroup[] = [
  {
    label: 'Données',
    kinds: [
      { kind: 'insert', verb: 'INSERT' },
      { kind: 'update', verb: 'UPDATE' },
      { kind: 'delete', verb: 'DELETE' },
      { kind: 'truncate_table', verb: 'TRUNCATE' },
    ],
  },
  {
    label: 'Tables',
    kinds: [
      { kind: 'create_table', verb: 'CREATE' },
      { kind: 'alter_table', verb: 'ALTER' },
      { kind: 'rename_table', verb: 'RENAME' },
      { kind: 'drop_table', verb: 'DROP' },
    ],
  },
  {
    label: 'Tables temporaires',
    kinds: [
      { kind: 'create_temporary_table', verb: 'CREATE' },
      { kind: 'alter_temporary_table', verb: 'ALTER' },
      { kind: 'rename_temporary_table', verb: 'RENAME' },
      { kind: 'drop_temporary_table', verb: 'DROP' },
    ],
  },
  {
    label: 'Vues',
    kinds: [
      { kind: 'create_view', verb: 'CREATE' },
      { kind: 'drop_view', verb: 'DROP' },
    ],
  },
  {
    label: 'Fonctions',
    kinds: [
      { kind: 'create_function', verb: 'CREATE' },
      { kind: 'drop_function', verb: 'DROP' },
    ],
  },
  {
    label: 'Procédures',
    kinds: [
      { kind: 'create_procedure', verb: 'CREATE' },
      { kind: 'drop_procedure', verb: 'DROP' },
      { kind: 'call', verb: 'CALL' },
    ],
  },
  {
    label: 'Événements',
    kinds: [
      { kind: 'create_event', verb: 'CREATE' },
      { kind: 'alter_event', verb: 'ALTER' },
      { kind: 'drop_event', verb: 'DROP' },
    ],
  },
  {
    label: 'Déclencheurs',
    kinds: [
      { kind: 'create_trigger', verb: 'CREATE' },
      { kind: 'alter_trigger', verb: 'ALTER' },
      { kind: 'drop_trigger', verb: 'DROP' },
    ],
  },
  {
    label: 'Schémas',
    kinds: [
      { kind: 'create_schema', verb: 'CREATE' },
      { kind: 'alter_schema', verb: 'ALTER' },
      { kind: 'drop_schema', verb: 'DROP' },
    ],
  },
  {
    label: 'Rôles et droits',
    kinds: [
      { kind: 'create_role', verb: 'CREATE' },
      { kind: 'alter_role', verb: 'ALTER' },
      { kind: 'grant', verb: 'GRANT' },
      { kind: 'drop_role', verb: 'DROP' },
    ],
  },
  {
    label: 'Serveurs distants',
    kinds: [
      { kind: 'create_server', verb: 'CREATE' },
      { kind: 'alter_server', verb: 'ALTER' },
      { kind: 'drop_server', verb: 'DROP' },
    ],
  },
  {
    label: 'Réplication',
    kinds: [
      { kind: 'create_replication', verb: 'CREATE' },
      { kind: 'alter_replication', verb: 'ALTER' },
      { kind: 'drop_replication', verb: 'DROP' },
    ],
  },
  {
    label: 'Tablespaces',
    kinds: [
      { kind: 'create_tablespace', verb: 'CREATE' },
      { kind: 'alter_tablespace', verb: 'ALTER' },
      { kind: 'drop_tablespace', verb: 'DROP' },
    ],
  },
  {
    label: 'Fichiers',
    kinds: [
      { kind: 'attach', verb: 'ATTACH' },
      { kind: 'maintenance', verb: 'VACUUM' },
      { kind: 'file_write', verb: 'COPY TO' },
    ],
  },
  {
    label: 'Extensions et secrets',
    kinds: [
      { kind: 'extensions', verb: 'INSTALL' },
      { kind: 'persistent_secrets', verb: 'SECRET' },
    ],
  },
  {
    label: 'Réglages',
    kinds: [
      { kind: 'security_settings', verb: 'SET' },
      { kind: 'server_settings', verb: 'GLOBAL' },
    ],
  },
  {
    label: 'Serveur',
    kinds: [
      { kind: 'sessions', verb: 'KILL' },
      { kind: 'server_control', verb: 'SHUTDOWN' },
    ],
  },
]

/**
 * Statements of the catalog read, kept for the page: they change only with
 * the executable. A failed reading is forgotten, to be tried again.
 */
let read: Promise<WriteKindStatement[]> | null = null

/**
 * Reads the statements under the write switches, once for the page.
 */
export async function fetchWriteKindStatements(): Promise<WriteKindStatement[]> {
  read ??= request<WriteKindStatement[]>('GET', '/api/write-kinds', undefined, {
    sync: false,
  }).catch((failure: unknown) => {
    read = null
    throw failure
  })
  return read
}

/**
 * Names of flavors as a French list: `MySQL`, `MySQL et MariaDB`,
 * `MySQL, MariaDB et SQLite`.
 *
 * @param flavors Flavors, at least one.
 */
function flavorList(flavors: Flavor[]): string {
  const names = flavors.map((flavor) => FLAVORS[flavor].name)
  const last = names.pop()
  return names.length === 0 ? (last ?? '') : `${names.join(', ')} et ${last}`
}

/**
 * Flavors of statements, in the order of `FLAVORS`, each once.
 *
 * @param statements Statements of the catalog.
 */
function flavorsOf(statements: WriteKindStatement[]): Flavor[] {
  const flavors = new Set(statements.flatMap((statement) => statement.flavors))
  return (Object.keys(FLAVORS) as Flavor[]).filter((flavor) => flavors.has(flavor))
}

/**
 * Statements as a list: each one once, followed by its engines when they
 * are not all those of the switch (`COPY … FROM (PostgreSQL, DuckDB)`).
 *
 * @param statements Statements of the catalog, of one switch.
 * @param all Flavors of the switch.
 */
function statementList(statements: WriteKindStatement[], all: Flavor[]): string {
  const names = [...new Set(statements.map((statement) => statement.statement))]
  return names
    .map((name) => {
      const flavors = flavorsOf(statements.filter((statement) => statement.statement === name))
      return flavors.length === all.length
        ? name
        : `${name} (${flavors.map((flavor) => FLAVORS[flavor].name).join(', ')})`
    })
    .join(', ')
}

/**
 * Other switches a statement needs beside `kind`, by their statements:
 * `DELETE`, `CREATE FUNCTION et CREATE PROCEDURE`.
 *
 * @param statement Statement of the catalog.
 * @param kind Kind of write the tooltip is of.
 */
function companions(statement: WriteKindStatement, kind: WriteKind): string {
  return statement.kinds
    .filter((other) => other !== kind)
    .map((other) => WRITE_KIND_STATEMENTS[other])
    .join(' et ')
}

/**
 * Tooltip of a kind in the settings: its statement as title; as
 * description, its remark, the other statements it covers alone, those it
 * covers with other switches, then the engines it concerns, each on its
 * line.
 *
 * @param kind Kind of write.
 * @param catalog
 *     Statements of the catalog (`fetchWriteKindStatements`); `null` while
 *     unknown: the tooltip then gives the remark alone.
 */
export function writeKindTooltip(
  kind: WriteKind,
  catalog: WriteKindStatement[] | null = null,
): { title: string; description?: string } {
  const lines: string[] = []
  const remark = WRITE_KIND_REMARKS[kind]
  if (remark !== undefined) {
    lines.push(remark)
  }
  const statements = (catalog ?? []).filter((statement) => statement.kinds.includes(kind))
  const all = flavorsOf(statements)
  const alone = statements.filter((statement) => statement.kinds.length === 1 && !statement.title)
  if (alone.length > 0) {
    lines.push(`Aussi : ${statementList(alone, all)}`)
  }
  const shared = new Map<string, WriteKindStatement[]>()
  for (const statement of statements.filter((each) => each.kinds.length > 1)) {
    const key = companions(statement, kind)
    shared.set(key, [...(shared.get(key) ?? []), statement])
  }
  for (const [other, group] of shared) {
    lines.push(`Avec ${other} : ${statementList(group, all)}`)
  }
  if (all.length > 0) {
    lines.push(`Pour ${flavorList(all)}`)
  }
  return {
    title: WRITE_KIND_STATEMENTS[kind],
    description: lines.length === 0 ? undefined : lines.join('\n'),
  }
}
