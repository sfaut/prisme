/**
 * What an SQL editor (`SqlEditor.vue`) knows of the session its text runs on:
 * dialect and version of the server, names of its catalog for the
 * completion, current namespace, errors that the engine placed in the text.
 * Shared by the documents that hold SQL: the editor and the notebook.
 */

import { type Ref, computed } from 'vue'

import type { DialectOptions } from '@/api/generated/DialectOptions'
import { innerLevel } from '@/api/namespaceLevels'
import { errorOffset } from '@/api/querySession/selectors'
import type { SessionState } from '@/api/querySession/state'
import { DEFAULT_INDENT_SIZE } from '@/components/editor/editorIndent'
import type { EngineError } from '@/components/editor/engineErrors'
import { useCatalogStore } from '@/stores/catalog'
import { useSettingsStore } from '@/stores/settings'

/**
 * Context of a text of SQL.
 *
 * @param state State of the session the text runs on.
 * @param connectionId Connection of the session, whose catalog the navigator loads.
 * @param sql Text.
 */
export function useSqlContext(
  state: SessionState,
  connectionId: () => number,
  sql: Readonly<Ref<string>>,
) {
  const catalog = useCatalogStore()
  const settings = useSettingsStore()

  /**
   * Lexical settings of the session (`ANSI_QUOTES`, `NO_BACKSLASH_ESCAPES`),
   * those of a session without modes as long as the source is unknown.
   */
  const dialectOptions = computed<DialectOptions>(() => ({
    ansi_quotes: state.server?.ansi_quotes ?? false,
    no_backslash_escapes: state.server?.no_backslash_escapes ?? false,
  }))

  /**
   * Width of an indentation level, in spaces: that of the settings.
   */
  const indentSize = computed(() => settings.settings?.indent_size ?? DEFAULT_INDENT_SIZE)

  /**
   * Databases of the connection's catalog, offered by the completion.
   */
  const schemas = computed(() => catalog.catalogOf(connectionId())?.schemas ?? [])

  /**
   * Errors that the engine placed in the queries of the last batch, where
   * they still are in the text: its message, the first line of its answer.
   */
  const engineErrors = computed<EngineError[]>(() =>
    state.tabs
      .filter((tab) => tab.batch === state.batch)
      .flatMap((tab) => {
        const at = errorOffset(tab, sql.value)
        const answer = tab.error?.answer?.text.split('\n')[0]
        return at === null || answer === undefined ? [] : [{ at, message: answer }]
      }),
  )

  /**
   * Properties of the SQL editor that the session gives. The default schema
   * is the innermost level of the current namespace, the one the statements
   * see unqualified (the database of MySQL).
   */
  const editorProps = computed(() => ({
    flavor: state.server?.flavor ?? ('mysql' as const),
    version: state.server?.version ?? null,
    dialectOptions: dialectOptions.value,
    schemas: schemas.value,
    level: innerLevel(state.server?.capabilities),
    typesAsWritten: state.server?.capabilities.case_sensitive_types,
    defaultSchema: state.namespace[state.namespace.length - 1] ?? null,
    indentSize: indentSize.value,
    engineErrors: engineErrors.value,
  }))

  return { dialectOptions, indentSize, editorProps }
}
