/**
 * Kinds of write that the settings allow or not (`WriteKind`, classified by
 * the server in `crates/dialects/src/classify.rs`): their statement, for the
 * messages and the settings, and their groups in the settings.
 */

import { FLAVORS } from './flavors'
import type { Flavor } from './generated/Flavor'
import type { WriteKind } from './generated/WriteKind'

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
 * Other statements that a kind allows, alone or with another kind.
 */
export const WRITE_KIND_NOTES: Partial<Record<WriteKind, string>> = {
  insert:
    'Tables temporaires comprises. Aussi COPY … FROM (DuckDB, PostgreSQL), LOAD DATA et LOAD XML (MySQL, MariaDB). Avec DELETE : REPLACE, INSERT OR REPLACE. Avec UPDATE : INSERT … ON DUPLICATE KEY UPDATE, INSERT … ON CONFLICT DO UPDATE, UPDATE … FOR PORTION OF (MariaDB).',
  update:
    'Sur une table ou plusieurs (jointure), tables temporaires comprises. Avec DELETE : UPDATE OR REPLACE.',
  delete:
    'Sur une table ou plusieurs (jointure), tables temporaires comprises. Aussi DELETE HISTORY (MariaDB). Avec INSERT : REPLACE, INSERT OR REPLACE, DELETE … FOR PORTION OF (MariaDB). Avec UPDATE : UPDATE OR REPLACE.',
  truncate_table: 'Tables temporaires comprises',
  create_table:
    'Aussi CREATE VIRTUAL TABLE (SQLite), CREATE SEQUENCE (MariaDB, PostgreSQL), CREATE SPATIAL REFERENCE SYSTEM et IMPORT TABLE (MySQL), CREATE TABLE … AS, SELECT … INTO, les tables étrangères, IMPORT FOREIGN SCHEMA, les types, domaines, collations, conversions et objets de la recherche plein texte (PostgreSQL), qui suivent les interrupteurs des tables pour leur modification et leur suppression',
  alter_table:
    'Aussi CREATE INDEX et DROP INDEX, ALTER SEQUENCE (MariaDB, PostgreSQL), les colonnes, contraintes, statistiques étendues et politiques (PostgreSQL)',
  drop_table: 'Aussi DROP SEQUENCE (MariaDB, PostgreSQL) et DROP SPATIAL REFERENCE SYSTEM (MySQL)',
  create_function:
    'Aussi ALTER FUNCTION, les agrégats, opérateurs, conversions de type et transformations (PostgreSQL), et avec CREATE PROCEDURE : CREATE PACKAGE (MariaDB), ALTER ROUTINE (PostgreSQL)',
  create_procedure:
    'Aussi ALTER PROCEDURE, et avec CREATE FUNCTION : CREATE PACKAGE (MariaDB), ALTER ROUTINE (PostgreSQL)',
  drop_function:
    'Aussi les agrégats, opérateurs, conversions de type et transformations (PostgreSQL). Avec DROP PROCEDURE : DROP PACKAGE (MariaDB), DROP ROUTINE (PostgreSQL)',
  create_temporary_table:
    'Prisme suit les tables temporaires créées par la session, et celles du schéma temp de SQLite : les changements qui ne portent que sur elles relèvent de ce groupe, leurs données du groupe Données',
  alter_temporary_table: 'Aussi CREATE INDEX et DROP INDEX',
  drop_temporary_table: 'Aussi DROP TABLE, quand toutes les tables nommées sont temporaires',
  create_view: 'Aussi ALTER VIEW, et les vues matérialisées (PostgreSQL)',
  drop_view: 'Aussi DROP MATERIALIZED VIEW (PostgreSQL)',
  call: 'Une procédure (MySQL, MariaDB, PostgreSQL), une fonction de table (DuckDB) ou un bloc DO (PostgreSQL), qui peut tout faire',
  create_trigger: "Aussi les déclencheurs d'événement et les règles (PostgreSQL)",
  alter_trigger: "Aussi les déclencheurs d'événement et les règles (PostgreSQL)",
  drop_trigger: "Aussi les déclencheurs d'événement et les règles (PostgreSQL)",
  create_schema:
    'Aussi CREATE DATABASE (MySQL, MariaDB, dont les bases sont les schémas, et PostgreSQL)',
  alter_schema:
    'Aussi ALTER DATABASE (MySQL, MariaDB, PostgreSQL) et COMMENT ON SCHEMA (DuckDB, PostgreSQL)',
  drop_schema:
    'Aussi DROP DATABASE (MySQL, MariaDB, PostgreSQL). Supprime aussi tout ce que le schéma contient.',
  create_role: 'Aussi CREATE GROUP (PostgreSQL)',
  alter_role:
    'Aussi RENAME USER, SET PASSWORD, SET DEFAULT ROLE (MySQL, MariaDB) et ALTER GROUP (PostgreSQL)',
  grant:
    "Aussi ALTER DEFAULT PRIVILEGES, REASSIGN OWNED et le propriétaire d'un grand objet (PostgreSQL). Avec les DROP de chaque objet : DROP OWNED.",
  drop_role: 'Aussi DROP GROUP (PostgreSQL)',
  create_server:
    "Aussi les wrappers de données étrangères et les correspondances d'utilisateurs (PostgreSQL)",
  alter_server:
    "Aussi les wrappers de données étrangères et les correspondances d'utilisateurs (PostgreSQL)",
  drop_server:
    "Aussi les wrappers de données étrangères et les correspondances d'utilisateurs (PostgreSQL)",
  server_settings:
    "Réglages du serveur, pour toutes ses sessions : SET GLOBAL, SET PERSIST, RESET PERSIST (MySQL, MariaDB), SET GLOBAL et RESET GLOBAL de l'instance (DuckDB), ALTER SYSTEM (PostgreSQL)",
  attach:
    'Pour la session, même en lecture seule. Un fichier nommé par un chemin absolu, ou :memory: ; une base attachée en lecture seule le reste. Aussi USE et CONNECT (DuckDB).',
  maintenance:
    'Aussi ANALYZE, OPTIMIZE, REPAIR et CHECK TABLE, FLUSH, CACHE INDEX, LOAD INDEX (MySQL, MariaDB), CLUSTER, REPACK et REFRESH MATERIALIZED VIEW (PostgreSQL), et les pragmas qui écrivent dans le fichier : optimize, wal_checkpoint, incremental_vacuum (SQLite), force_checkpoint (DuckDB), et les fonctions checkpoint et force_checkpoint. VACUUM INTO reste refusé.',
  file_write:
    'Dans les dossiers autorisés de la connexion (DuckDB) ; sur le serveur, dans le dossier que permet secure_file_priv (MySQL, MariaDB : SELECT … INTO OUTFILE, INTO DUMPFILE), et CLONE LOCAL DATA DIRECTORY (MySQL) ; COPY … TO un fichier du serveur (PostgreSQL), COPY … TO STDOUT et TO PROGRAM restant refusés',
  extensions:
    "Les plugins et composants : INSTALL PLUGIN, INSTALL COMPONENT, CREATE FUNCTION … SONAME (MySQL, MariaDB). CREATE, ALTER et DROP EXTENSION, les langages procéduraux, les méthodes d'accès et LOAD (PostgreSQL). Pour DuckDB, depuis le dépôt officiel core. Aussi les fonctions d'extensions qui écrivent hors de DuckDB : postgres_execute, mysql_execute…",
  persistent_secrets:
    'Secrets gardés en clair par DuckDB dans le dossier de données. Les secrets temporaires restent libres.',
  security_settings:
    'Accès externe, dossiers autorisés, extensions, secrets, journaux, proxy. SET GLOBAL reste refusé.',
  sessions:
    'Requêtes et sessions du serveur arrêtées : KILL, KILL QUERY, KILL USER (MySQL, MariaDB)',
  server_control:
    'Aussi ALTER INSTANCE, CLONE INSTANCE, LOCK INSTANCE FOR BACKUP (MySQL), BACKUP STAGE et BACKUP LOCK (MariaDB)',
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
 * Tooltip of a kind in the settings: its statement, then what else it allows
 * and the engines it concerns.
 *
 * @param kind Kind of write.
 * @param flavors
 *     Flavors whose engine knows the kind (`flavorsOfWriteKind`); `null`
 *     while unknown.
 * @returns
 *     The statement as title; its note, then the engines it concerns, each
 *     on its line, as description.
 */
export function writeKindTooltip(
  kind: WriteKind,
  flavors: Flavor[] | null = null,
): { title: string; description?: string } {
  const engines = flavors === null || flavors.length === 0 ? null : `Pour ${flavorList(flavors)}`
  const lines = [WRITE_KIND_NOTES[kind], engines].filter((line) => line != null)
  return {
    title: WRITE_KIND_STATEMENTS[kind],
    description: lines.length === 0 ? undefined : lines.join('\n'),
  }
}
