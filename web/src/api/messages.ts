/**
 * Messages of the errors sent by the server, written by the interface.
 *
 * The server tells what went wrong as data (`ErrorDetail`: a code and its
 * parameters); the interface writes the message, in the user's language.
 * A message (`Message`) holds two parts, kept apart:
 *
 * - the text that Prisme writes, in the language of the interface (the keys
 *   `errors.*` of `src/locales`);
 * - the answer of another program (the target server, the driver, the
 *   system, the SQL parser), as it wrote it, in its own language, with the
 *   sentence that says who wrote it; `UiMessage` shows it preformatted.
 *
 * The `switch` on the codes is exhaustive: `vue-tsc` refuses a code without
 * its message.
 */

import type { ConnectFailure } from './generated/ConnectFailure'
import type { EngineAnswer } from './generated/EngineAnswer'
import type { ErrorDetail } from './generated/ErrorDetail'
import type { FailureCause } from './generated/FailureCause'
import type { Field } from './generated/Field'
import type { Flavor } from './generated/Flavor'
import type { LocationError } from './generated/LocationError'
import { i18n } from '@/i18n'

import { FLAVORS } from './flavors'
import { QUALIFIED_KIND_STATEMENTS } from './qualifiedNames'
import { writeKindStatement } from './writeKinds'

const t = i18n.global.t

/**
 * Label of each field, as the forms show it.
 */
const FIELD_LABELS: Record<Field, () => string> = {
  name: () => t('errors.field.name'),
  host: () => t('errors.field.host'),
  username: () => t('errors.field.username'),
  database_name: () => t('errors.field.database_name'),
  port: () => t('errors.field.port'),
  tls_authority: () => t('errors.field.tls_authority'),
  init_sql: () => t('errors.field.init_sql'),
  session_timeout_minutes: () => t('errors.field.session_timeout_minutes'),
  first_name: () => t('errors.field.first_name'),
  last_name: () => t('errors.field.last_name'),
  history_retention_days: () => t('errors.field.history_retention_days'),
  debug_retention_days: () => t('errors.field.debug_retention_days'),
  closed_editors_retention_days: () => t('errors.field.closed_editors_retention_days'),
  indent_size: () => t('errors.field.indent_size'),
  editor_save_ms: () => t('errors.field.editor_save_ms'),
  editor_max_megabytes: () => t('errors.field.editor_max_megabytes'),
  concat_max_bytes: () => t('errors.field.concat_max_bytes'),
  pivot_refresh_ms: () => t('errors.field.pivot_refresh_ms'),
  remote_connect_timeout_seconds: () => t('errors.field.remote_connect_timeout_seconds'),
  remote_download_timeout_minutes: () => t('errors.field.remote_download_timeout_minutes'),
  remote_max_megabytes: () => t('errors.field.remote_max_megabytes'),
  remote_cache_days: () => t('errors.field.remote_cache_days'),
  alias: () => t('errors.field.alias'),
  allowed_folder: () => t('errors.field.allowed_folder'),
  time_zone: () => t('errors.field.time_zone'),
  description: () => t('errors.field.description'),
  badge: () => t('errors.field.badge'),
  notebook_sql_lines: () => t('errors.field.notebook_sql_lines'),
  notebook_result_rows: () => t('errors.field.notebook_result_rows'),
  notebook_width_percent: () => t('errors.field.notebook_width_percent'),
  notebook_link_levels: () => t('errors.field.notebook_link_levels'),
  notebook_link_gap: () => t('errors.field.notebook_link_gap'),
}

/**
 * Unit of the numbers of a field, if it has one.
 */
const FIELD_UNITS: Partial<Record<Field, () => string>> = {
  session_timeout_minutes: () => t('errors.unit.minutes'),
  history_retention_days: () => t('errors.unit.days'),
  debug_retention_days: () => t('errors.unit.days'),
  closed_editors_retention_days: () => t('errors.unit.days'),
  indent_size: () => t('errors.unit.spaces'),
  editor_save_ms: () => t('errors.unit.milliseconds'),
  editor_max_megabytes: () => t('errors.unit.megabytes'),
  concat_max_bytes: () => t('errors.unit.bytes'),
  pivot_refresh_ms: () => t('errors.unit.milliseconds'),
  remote_connect_timeout_seconds: () => t('errors.unit.seconds'),
  remote_download_timeout_minutes: () => t('errors.unit.minutes'),
  remote_max_megabytes: () => t('errors.unit.megabytes'),
  remote_cache_days: () => t('errors.unit.days'),
  notebook_sql_lines: () => t('errors.unit.lines'),
  notebook_result_rows: () => t('errors.unit.lines'),
  notebook_width_percent: () => t('errors.unit.percent'),
  notebook_link_levels: () => t('errors.unit.levels'),
  notebook_link_gap: () => t('errors.unit.pixels'),
}

/**
 * Code of the language shown, for the notation of the numbers.
 */
function locale(): string {
  return i18n.global.locale.value
}

/**
 * Number in the notation of the language shown (`50 000` in French).
 *
 * @param value Number.
 */
function number(value: number): string {
  return value.toLocaleString(locale())
}

/**
 * A megabyte, in bytes: the sizes shown are in units of the SI.
 */
export const MEGABYTE = 1_000_000

/**
 * Size in megabytes (10^6 bytes), to the tenth, in the notation of the language shown (`12,4 Mo`).
 *
 * @param bytes Size in bytes.
 */
export function megabytes(bytes: number): string {
  const value = bytes / MEGABYTE
  return `${value.toLocaleString(locale(), { maximumFractionDigits: 1 })} ${t('errors.unit.megabytes')}`
}

/**
 * Answer of another program than Prisme (target server, driver, system,
 * SQL parser), as it wrote it.
 */
export interface Answer {
  /**
   * Sentence of Prisme that says who wrote it, without its colon
   * (`PostgreSQL answered (42P01 undefined_table)`).
   */
  author: string
  /**
   * Text of the answer, as it was written: its spaces and line breaks kept.
   */
  text: string
}

/**
 * Message for the user: the text of Prisme, then the answer of another
 * program that explains it, if any.
 */
export interface Message {
  /**
   * Sentences of Prisme, empty when the message is only an answer.
   */
  text: string
  /**
   * Answer quoted after the text, `null` if none.
   */
  answer: Answer | null
}

/**
 * Message of Prisme alone, without an answer.
 *
 * @param text Sentences of Prisme.
 */
export function plain(text: string): Message {
  return { text, answer: null }
}

/**
 * Message that is only the answer of another program.
 *
 * @param author Sentence that says who wrote it, without its colon.
 * @param text Text of the answer, as it was written.
 */
export function quoted(author: string, text: string): Message {
  return { text: '', answer: { author, text } }
}

/**
 * Message preceded by text of Prisme, written right before its own: the
 * caller gives the separator (`" : "`, a blank line).
 *
 * @param before Text written before, its separator included.
 * @param message Message to complete.
 */
export function prefixed(before: string, message: Message): Message {
  return { text: `${before}${message.text}`, answer: message.answer }
}

/**
 * Message after a sentence of Prisme, a blank line between them.
 *
 * @param sentence Sentence of Prisme.
 * @param message Message that follows it.
 */
export function after(sentence: string, message: Message): Message {
  return prefixed(message.text === '' ? sentence : `${sentence}\n\n`, message)
}

/**
 * Message written as one text, for what only takes text (journal of the
 * notifications, tooltip, diagnostic of the editor): its text, then the
 * author of its answer and the answer.
 *
 * @param message Message.
 */
export function flatText(message: Message): string {
  if (message.answer === null) {
    return message.text
  }
  const answer = t('errors.answer.flat', {
    author: message.answer.author,
    text: message.answer.text,
  })
  return message.text === '' ? answer : `${message.text}\n\n${answer}`
}

/**
 * Line of a statement where an engine places its error, followed by a caret
 * under the character, as `psql` writes them (`LINE 2: …` then `^`); tabs
 * kept under tabs, so that the caret stays under its character.
 *
 * @param statement Statement that failed.
 * @param position Character where the error is, counted from 1.
 */
function errorLine(statement: string, position: number): string {
  const before = Array.from(statement)
    .slice(0, position - 1)
    .join('')
  const start = before.lastIndexOf('\n') + 1
  const end = statement.indexOf('\n', start)
  const line = statement.slice(start, end === -1 ? undefined : end).replace(/\r$/, '')
  const label = `LINE ${before.split('\n').length}: `
  const under = Array.from(before.slice(start), (character) => (character === '\t' ? '\t' : ' '))
  return `${label}${line}\n${' '.repeat(label.length)}${under.join('')}^`
}

/**
 * Text of the answer of an engine, as `psql` writes it after the level of
 * the error: its message, the line of the statement where the error is with
 * its caret, then the detail and the hint of the engine
 * (`docs/roadmaps/POSTGRESQL.md`, decision 52).
 *
 * @param answer Answer of the engine.
 * @param statement Statement that failed, `''` when unknown.
 */
function engineText(answer: EngineAnswer, statement: string): string {
  return [
    answer.message,
    ...(answer.position === undefined || statement === ''
      ? []
      : [errorLine(statement, answer.position)]),
    ...(answer.detail === undefined ? [] : [`DETAIL:  ${answer.detail}`]),
    ...(answer.hint === undefined ? [] : [`HINT:  ${answer.hint}`]),
  ].join('\n')
}

/**
 * Answer of the target server, or message of the driver or of the system,
 * with its author.
 *
 * @param cause Text and author of the failure.
 * @param flavor Flavor of the server, when known.
 * @param statement
 *     Statement that failed, `''` when unknown: an engine that places its
 *     error in it gets the line of the error quoted.
 */
function causeAnswer(cause: FailureCause, flavor: Flavor | null = null, statement = ''): Message {
  switch (cause.source) {
    case 'server': {
      const server =
        flavor === null
          ? t('errors.answer.the_server')
          : t('errors.answer.the_flavor_server', { name: FLAVORS[flavor].name })
      return quoted(
        t('errors.answer.server', {
          server,
          number: cause.number,
          sqlstate: cause.sqlstate,
        }),
        cause.message,
      )
    }
    case 'engine': {
      const engine = flavor === null ? t('errors.answer.the_engine') : FLAVORS[flavor].name
      // A code that is a number (SQLite) completes the name; one that is a
      // name (`DatabaseCatalog` of DuckDB's C interface) repeats it.
      const author = /^\d+$/.test(cause.code)
        ? t('errors.answer.engine_code', { engine, name: cause.name, code: cause.code })
        : t('errors.answer.engine', { engine, name: cause.name })
      return quoted(author, engineText(cause, statement))
    }
    case 'driver':
      return quoted(
        flavor === null
          ? t('errors.answer.driver')
          : t('errors.answer.driver_named', { driver: FLAVORS[flavor].driver }),
        cause.message,
      )
    case 'system':
      return quoted(t('errors.answer.system'), cause.message)
  }
}

/**
 * Message of Prisme, followed by the text that explains it.
 *
 * @param sentence Sentence of Prisme.
 * @param cause Text and author of the failure.
 * @param flavor Flavor of the server, when known.
 * @param statement Statement that failed, `''` when unknown.
 */
function withCause(
  sentence: string,
  cause: FailureCause,
  flavor: Flavor | null = null,
  statement = '',
): Message {
  return after(sentence, causeAnswer(cause, flavor, statement))
}

/**
 * Message of a failed connection.
 *
 * @param failure Why the connection could not open.
 */
export function connectMessage(failure: ConnectFailure): Message {
  switch (failure.reason) {
    case 'refused':
      return plain(t('errors.connect.refused', { address: failure.address }))
    case 'unreachable':
      return plain(t('errors.connect.unreachable', { address: failure.address }))
    case 'timeout':
      return plain(
        t('errors.connect.timeout', { address: failure.address, seconds: failure.seconds }),
      )
    case 'access_denied':
      return withCause(
        t('errors.connect.access_denied', { username: failure.username }),
        failure.cause,
      )
    case 'host_not_allowed':
      return withCause(
        t('errors.connect.host_not_allowed', { username: failure.username }),
        failure.cause,
      )
    case 'unknown_database':
      return plain(
        t('errors.connect.unknown_database', {
          database: failure.database,
          address: failure.address,
        }),
      )
    case 'database_access_denied':
      return plain(
        t('errors.connect.database_access_denied', {
          username: failure.username,
          database: failure.database,
        }),
      )
    case 'server_refused':
      return withCause(
        t('errors.connect.server_refused', { address: failure.address }),
        failure.cause,
      )
    case 'tls_unavailable':
      return plain(t('errors.connect.tls_unavailable', { address: failure.address }))
    case 'tls_required':
      return withCause(
        t('errors.connect.tls_required', { address: failure.address }),
        failure.cause,
      )
    case 'tls_certificate':
      return withCause(
        t('errors.connect.tls_certificate', { address: failure.address }),
        failure.cause,
      )
    case 'unsupported_authentication':
      return plain(
        t('errors.connect.unsupported_authentication', {
          username: failure.username,
          plugin: failure.plugin,
        }),
      )
    case 'file_not_found':
      return plain(t('errors.connect.file_not_found', { location: failure.location }))
    case 'not_a_database':
      return withCause(
        t('errors.connect.not_a_database', { location: failure.location }),
        failure.cause,
      )
    case 'file_unreadable':
      return withCause(
        t('errors.connect.file_unreadable', { location: failure.location }),
        failure.cause,
      )
    case 'location':
      return locationMessage(failure.error)
    case 'other':
      return withCause(t('errors.connect.other', { address: failure.address }), failure.cause)
  }
}

/**
 * Message of a location refused, or that could not be reached.
 *
 * @param error Why the location is refused or unreachable.
 */
export function locationMessage(error: LocationError): Message {
  switch (error.code) {
    case 'empty':
      return plain(t('errors.location.empty'))
    case 'too_long':
      return plain(t('errors.location.too_long', { max: error.max }))
    case 'relative_path':
      return plain(t('errors.location.relative_path', { address: error.address }))
    case 'invalid_url':
      return plain(t('errors.location.invalid_url', { address: error.address }))
    case 'credentials':
      return plain(t('errors.location.credentials', { address: error.address }))
    case 'not_served':
      return plain(t('errors.location.not_served', { scheme: error.scheme }))
    case 'unknown_scheme':
      return plain(t('errors.location.unknown_scheme', { scheme: error.scheme }))
    case 'already_exists':
      return plain(t('errors.location.already_exists', { address: error.address }))
    case 'too_large':
      return plain(t('errors.location.too_large', { max: megabytes(error.max_bytes) }))
    case 'not_creatable':
      return plain(t('errors.location.not_creatable', { scheme: error.scheme }))
    case 'unreachable':
      return quoted(t('errors.location.unreachable', { address: error.address }), error.message)
  }
}

/**
 * Message of an error sent by the server.
 *
 * @param detail What went wrong.
 * @param statement
 *     Statement that failed, `''` when unknown: the line where an engine
 *     places its error is quoted from it.
 */
export function describe(detail: ErrorDetail, statement = ''): Message {
  switch (detail.code) {
    case 'not_found':
      return plain(t('errors.describe.not_found'))
    case 'internal':
      return plain(t('errors.describe.internal'))
    case 'no_connection':
      return plain(t('errors.describe.no_connection'))
    case 'field_length': {
      const bounds =
        detail.min === 0
          ? t('errors.describe.length_at_most', { max: number(detail.max) })
          : t('errors.describe.length_between', {
              min: number(detail.min),
              max: number(detail.max),
            })
      return plain(
        t('errors.describe.field_length', {
          label: FIELD_LABELS[detail.field](),
          bounds,
          length: number(detail.length),
        }),
      )
    }
    case 'unreadable_connection_url':
      return plain(t('errors.describe.unreadable_connection_url', { reason: detail.reason }))
    case 'unknown_url_scheme':
      return plain(t('errors.describe.unknown_url_scheme', { scheme: detail.scheme }))
    case 'database_change_in_transaction':
      return plain(t('errors.describe.database_change_in_transaction'))
    case 'name_bytes':
      return plain(
        t('errors.describe.name_bytes', {
          label: FIELD_LABELS[detail.field](),
          max: number(detail.max),
          length: number(detail.length),
        }),
      )
    case 'field_range': {
      const unit = FIELD_UNITS[detail.field]
      const values = {
        label: FIELD_LABELS[detail.field](),
        min: number(detail.min),
        max: number(detail.max),
      }
      return plain(
        unit === undefined
          ? t('errors.describe.field_range', values)
          : t('errors.describe.field_range_unit', { ...values, unit: unit() }),
      )
    }
    case 'editor_text_too_large':
      return plain(
        t('errors.describe.editor_text_too_large', {
          size: megabytes(detail.bytes),
          max: number(detail.max_megabytes),
        }),
      )
    case 'row_limit_not_allowed':
      return plain(
        t('errors.describe.row_limit_not_allowed', {
          value: number(detail.value),
          choices: detail.choices.map(number).join(', '),
        }),
      )
    case 'duplicate_connection_name':
      return plain(t('errors.describe.duplicate_connection_name', { name: detail.name }))
    case 'connection_in_use':
      return plain(t('errors.describe.connection_in_use', { names: detail.documents.join(', ') }))
    case 'name_character':
      return plain(t('errors.describe.name_character', { character: detail.character }))
    case 'cell_name_reserved':
      return plain(t('errors.describe.cell_name_reserved', { suffix: detail.suffix }))
    case 'duplicate_cell_name':
      return plain(t('errors.describe.duplicate_cell_name', { name: detail.name }))
    case 'second_result':
      return plain(t('errors.describe.second_result'))
    case 'result_protected':
      return plain(t('errors.describe.result_protected', { name: detail.name }))
    case 'cell_cycle':
      return plain(t('errors.describe.cell_cycle', { cells: detail.cells.join(' → ') }))
    case 'notebook_file_several':
      return plain(t('errors.describe.notebook_file_several', { files: detail.files.join(', ') }))
    case 'notebook_file_newer':
      return plain(t('errors.describe.notebook_file_newer'))
    case 'notebook_file_foreign':
      return plain(t('errors.describe.notebook_file_foreign'))
    case 'notebook_file_unusable':
      return plain(t('errors.describe.notebook_file_unusable', { cause: detail.cause }))
    case 'duplicate_library_folder':
      return plain(t('errors.describe.duplicate_library_folder', { name: detail.name }))
    case 'library_folder_not_empty':
      return plain(t('errors.describe.library_folder_not_empty'))
    case 'library_folder_cycle':
      return plain(t('errors.describe.library_folder_cycle'))
    case 'settings_family':
      return plain(t('errors.describe.settings_family', { engine: detail.engine }))
    case 'main_database_first':
      return plain(t('errors.describe.main_database_first'))
    case 'too_many_databases':
      return plain(t('errors.describe.too_many_databases', { max: number(detail.max) }))
    case 'duplicate_alias':
      return plain(t('errors.describe.duplicate_alias', { alias: detail.alias }))
    case 'reserved_alias':
      return plain(t('errors.describe.reserved_alias', { alias: detail.alias }))
    case 'location':
      return prefixed(
        t('errors.location.alias', { alias: detail.alias }),
        locationMessage(detail.error),
      )
    case 'not_remote':
      return plain(t('errors.describe.not_remote', { alias: detail.alias }))
    case 'tls_mode_not_offered':
      return plain(
        t('errors.describe.tls_mode_not_offered', { engine: detail.engine, mode: detail.mode }),
      )
    case 'invalid_tls_authority':
      return after(
        t('errors.describe.invalid_tls_authority'),
        quoted(t('errors.answer.certificates'), detail.reason),
      )
    case 'invalid_time_zone':
      return plain(t('errors.describe.invalid_time_zone', { value: detail.value }))
    case 'invalid_charts':
      return plain(t('errors.describe.invalid_charts'))
    case 'invalid_language':
      return plain(t('errors.describe.invalid_language', { value: detail.value }))
    case 'relative_folder':
      return plain(t('errors.describe.relative_folder', { folder: detail.folder }))
    case 'duplicate_folder':
      return plain(t('errors.describe.duplicate_folder', { folder: detail.folder }))
    case 'init_sql_not_understood':
      return plain(t('errors.describe.init_sql_not_understood', { statement: detail.statement }))
    case 'init_sql_global_setting':
      return plain(t('errors.describe.init_sql_global_setting', { statement: detail.statement }))
    case 'init_sql_not_setting':
      return plain(t('errors.describe.init_sql_not_setting', { statement: detail.statement }))
    case 'connect':
      return connectMessage(detail.failure)
    case 'missing_version':
      return plain(t('errors.describe.missing_version'))
    case 'init_query_failed':
      return withCause(
        t('errors.describe.init_query_failed', { statement: detail.statement }),
        detail.cause,
        null,
        detail.statement,
      )
    case 'query_failed':
      return causeAnswer(detail.cause, detail.flavor, statement)
    case 'catalog_unreadable': {
      const what =
        detail.schema === null
          ? t('errors.describe.catalog_databases')
          : t('errors.describe.catalog_database', { schema: detail.schema })
      return withCause(
        t('errors.describe.catalog_unreadable', { what }),
        detail.cause,
        detail.flavor,
      )
    }
    case 'query_interrupted':
      return plain(t('errors.describe.query_interrupted'))
    case 'session_closed':
      return plain(t('errors.describe.session_closed'))
    case 'connection_closed_by_server':
      return plain(t('errors.describe.connection_closed_by_server'))
    case 'no_query':
      return plain(t('errors.describe.no_query'))
    case 'multiple_queries':
      return plain(t('errors.describe.multiple_queries', { count: number(detail.count) }))
    case 'query_skipped':
      return plain(t('errors.describe.query_skipped'))
    case 'write_read_only':
      return plain(t('errors.describe.write_read_only'))
    case 'write_not_allowed': {
      const statements = detail.kinds.map(writeKindStatement).join(', ')
      return plain(t('errors.describe.write_not_allowed', { statements }, detail.kinds.length))
    }
    case 'unqualified_name': {
      const statements = detail.kinds.map((kind) => QUALIFIED_KIND_STATEMENTS[kind]).join(', ')
      return plain(t('errors.describe.unqualified_name', { statements }))
    }
    case 'attach_path_in_memory':
      return plain(
        t('errors.describe.attach_path_in_memory', { path: detail.path, uri: detail.uri }),
      )
    case 'write_forbidden':
      return plain(t('errors.describe.write_forbidden'))
    case 'read_write_transaction_read_only':
      return plain(t('errors.describe.read_write_transaction_read_only'))
    case 'xa_transaction_unsupported':
      return plain(t('errors.describe.xa_transaction_unsupported'))
    case 'refresh_refused':
      return plain(t('errors.describe.refresh_refused'))
    case 'unparsed_query_refused':
      return plain(t('errors.describe.unparsed_query_refused'))
    case 'output_clause_refused':
      return plain(t('errors.describe.output_clause_refused', { clause: detail.clause }))
    case 'settings_unreadable':
      return plain(t('errors.describe.settings_unreadable'))
    case 'invalid_message':
      return after(
        t('errors.describe.invalid_message'),
        quoted(t('errors.answer.json'), detail.cause),
      )
    case 'query_not_understood':
      return after(
        t('errors.describe.query_not_understood'),
        quoted(t('errors.answer.parser'), detail.cause),
      )
    case 'export_not_read':
      return plain(t('errors.describe.export_not_read'))
    case 'duplicate_columns':
      return plain(t('errors.describe.duplicate_columns', { names: detail.names.join(', ') }))
    case 'export_file':
      return after(
        t('errors.describe.export_file'),
        quoted(t('errors.answer.system'), detail.cause),
      )
    case 'export_file_missing':
      return plain(t('errors.describe.export_file_missing', { file: detail.file }))
    case 'outside_allowed_folders':
      return plain(t('errors.describe.outside_allowed_folders', { path: detail.path }))
    case 'folder_unreadable':
      return after(
        t('errors.describe.folder_unreadable', { path: detail.path }),
        quoted(t('errors.answer.system'), detail.cause),
      )
    case 'file_not_read':
      return plain(t('errors.describe.file_not_read', { path: detail.path }))
  }
}
