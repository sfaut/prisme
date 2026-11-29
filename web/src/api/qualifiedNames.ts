/**
 * Kinds of statement whose objects must be named with their database
 * (`QualifiedKind`, analysed by the server in
 * `crates/dialects/src/qualified.rs`): their statement, for the messages and
 * the settings.
 */

import type { QualifiedKind } from './generated/QualifiedKind'

/**
 * Statement of each kind, as the messages and the settings show it, in the
 * order of the settings.
 */
export const QUALIFIED_KIND_STATEMENTS: Record<QualifiedKind, string> = {
  drop_table: 'DROP TABLE',
  drop_index: 'DROP INDEX',
  drop_view: 'DROP VIEW',
  drop_function: 'DROP FUNCTION',
  drop_procedure: 'DROP PROCEDURE',
  drop_event: 'DROP EVENT',
  truncate_table: 'TRUNCATE TABLE',
}
