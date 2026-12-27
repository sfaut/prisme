/**
 * Capabilities of MySQL and MariaDB, as the server sends them with the
 * identity of a source (`crates/connectors/src/mysql/driver.rs`), and a MySQL
 * source, for the messages of the tests.
 */

import type { Capabilities } from '../generated/Capabilities'
import type { SourceInfo } from '../generated/SourceInfo'

/**
 * What MySQL and MariaDB can do.
 */
export const MYSQL_CAPABILITIES: Capabilities = {
  transactions: true,
  cancellation: true,
  parallel_sessions: true,
  shared_mode: false,
  switch_namespace: true,
  reopened_levels: 0,
  attachments: false,
  namespace_levels: ['database'],
  object_kinds: ['table', 'view', 'system_table', 'procedure', 'function', 'event'],
  object_depths: [1],
  server_kinds: [],
  foreign_keys: true,
  triggers: true,
  case_sensitive_types: false,
  write_kinds: [
    'insert',
    'update',
    'delete',
    'truncate_table',
    'create_table',
    'alter_table',
    'rename_table',
    'drop_table',
    'create_temporary_table',
    'alter_temporary_table',
    'rename_temporary_table',
    'drop_temporary_table',
    'create_view',
    'drop_view',
    'create_function',
    'drop_function',
    'create_procedure',
    'drop_procedure',
    'create_event',
    'alter_event',
    'drop_event',
  ],
  notices: true,
  rows_estimate: true,
  execution_progress: false,
  session_settings: [],
  files: null,
  server: {
    default_port: 3306,
    tls_port: null,
    tls_modes: ['disable', 'prefer', 'require', 'verify_ca', 'verify_full'],
    default_tls_mode: 'prefer',
    name_max_bytes: null,
    url_schemes: ['mysql', 'mariadb'],
    url_tls_parameters: ['ssl-mode'],
    url_tls_values: [
      { value: 'DISABLED', mode: 'disable' },
      { value: 'PREFERRED', mode: 'prefer' },
      { value: 'REQUIRED', mode: 'require' },
      { value: 'VERIFY_CA', mode: 'verify_ca' },
      { value: 'VERIFY_IDENTITY', mode: 'verify_full' },
    ],
  },
  extensions: false,
}

/**
 * Identity of a MySQL 8.4 server.
 */
export const MYSQL_SOURCE: SourceInfo = {
  flavor: 'mysql',
  version: '8.4.11',
  ansi_quotes: false,
  no_backslash_escapes: false,
  oldest_supported: null,
  capabilities: MYSQL_CAPABILITIES,
}
