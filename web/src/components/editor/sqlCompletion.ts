/**
 * Completion of the SQL editor from the connection's catalog.
 *
 * The catalog loaded for the navigator becomes the namespace of
 * `@codemirror/lang-sql`: databases, then their tables, views, functions and
 * procedures, then the columns of the tables. Completion then offers the
 * names of the current database without a prefix, and the columns after
 * `table.` or `alias.`. Each option shows its nature (namespace, named by
 * its level: `base`, `schéma`; table, view, function, procedure) or, for a
 * column, its type.
 *
 * A name that is not a plain identifier (space, dash, leading digit...) or
 * that is a reserved word of the server is inserted quoted: double quotes if
 * the `ANSI_QUOTES` mode is active on the session, backticks otherwise.
 */

import type { Completion } from '@codemirror/autocomplete'
import type { SQLNamespace } from '@codemirror/lang-sql'

import type { NamespaceLevel } from '@/api/generated/NamespaceLevel'
import { i18n } from '@/i18n'
import { levelNames } from '@/api/namespaceLevels'

import { type CatalogObject, type CatalogSchema, isRelation } from '@/stores/catalog'

import { displayedType, quoteIfNeeded, upperType } from '@/components/navigator/navigatorNodes'

/**
 * How the names of the completion are quoted.
 */
interface Quoting {
  /**
   * Is the `ANSI_QUOTES` mode active on the session?
   */
  ansiQuotes: boolean
  /**
   * Reserved words of the server, in capitals. A name that is one is quoted,
   * even after a dot, where the server would accept it bare: quotes keep it
   * valid everywhere.
   */
  reserved: ReadonlySet<string>
  /**
   * Does a name without quotes hold letters beyond ASCII
   * (`LexicalRules.unicode_names`)?
   */
  unicodeNames: boolean
}

/**
 * How the completion names the objects of a source. What is not given is
 * that of MySQL, no reserved word being known.
 */
export interface CompletionOptions extends Quoting {
  /**
   * Level of the namespaces, which names them.
   */
  level: NamespaceLevel
  /**
   * Does the case of the types count (`Capabilities.case_sensitive_types`)?
   */
  typesAsWritten: boolean
}

/**
 * Completion option of a name, quoted on insertion if it is not a plain
 * identifier or if it is a reserved word (`quoteIfNeeded`).
 *
 * Workaround: `lang-sql` does not quote the names given as `Completion`
 * objects (`docs/guides/DEVELOPER.md`, section "Workarounds"). It has its own rule
 * (`^[a-z_][a-z_\d]*$`), which it only applies to the names it receives as
 * plain strings.
 *
 * @param name Offered name.
 * @param quoting How the names are quoted.
 * @param rest Nature and detail of the option.
 */
function nameCompletion(
  name: string,
  quoting: Quoting,
  rest: Omit<Completion, 'label'>,
): Completion {
  const completion: Completion = { label: name, ...rest }
  const written = quoteIfNeeded(name, quoting.ansiQuotes, quoting.reserved, quoting.unicodeNames)
  if (written !== name) {
    completion.apply = written
  }
  return completion
}

/**
 * Namespace of the completion, built from the catalog, even incomplete: a
 * part not received yet is simply not offered.
 *
 * @param schemas Databases of the catalog.
 * @param options How the objects are named.
 */
export function completionSchema(
  schemas: CatalogSchema[],
  options: Partial<CompletionOptions> = {},
): SQLNamespace {
  const { level = 'database', typesAsWritten = false } = options
  const quoting: Quoting = {
    ansiQuotes: options.ansiQuotes ?? false,
    reserved: options.reserved ?? new Set(),
    unicodeNames: options.unicodeNames ?? true,
  }
  const namespace: Record<string, SQLNamespace> = {}
  for (const schema of schemas) {
    const children: Record<string, SQLNamespace> = {}
    for (const object of schema.objects ?? []) {
      if (isRelation(object)) {
        children[object.name] = tableNamespace(object, quoting, typesAsWritten)
      } else if (object.kind === 'procedure' || object.kind === 'function') {
        children[object.name] = routineNamespace(object, quoting)
      }
    }
    namespace[schema.name] = {
      self: nameCompletion(schema.name, quoting, {
        type: 'namespace',
        detail: levelNames(level).name,
      }),
      children,
    }
  }
  return namespace
}

/**
 * Namespace of a stored function or procedure: its name only.
 *
 * @param routine Routine of the catalog.
 * @param quoting How the names are quoted.
 */
function routineNamespace(routine: CatalogObject, quoting: Quoting): SQLNamespace {
  return {
    self: nameCompletion(routine.name, quoting, {
      type: 'function',
      detail:
        routine.kind === 'function'
          ? i18n.global.t('editor.completion.function')
          : i18n.global.t('editor.completion.procedure'),
    }),
    children: [],
  }
}

/**
 * Namespace of a table or a view: the table itself, then its columns with their type.
 *
 * @param table Table or view of the catalog.
 * @param quoting How the names are quoted.
 * @param typesAsWritten Does the case of the types count?
 */
function tableNamespace(
  table: CatalogObject,
  quoting: Quoting,
  typesAsWritten: boolean,
): SQLNamespace {
  return {
    self: nameCompletion(table.name, quoting, {
      type: 'type',
      detail:
        table.kind === 'table'
          ? i18n.global.t('editor.completion.table')
          : table.kind === 'dictionary'
            ? i18n.global.t('editor.completion.dictionary')
            : i18n.global.t('editor.completion.view'),
    }),
    children: (table.details?.columns ?? []).map((column) =>
      nameCompletion(column.name, quoting, {
        type: 'property',
        detail: typesAsWritten ? column.column_type : upperType(displayedType(column.column_type)),
      }),
    ),
  }
}
