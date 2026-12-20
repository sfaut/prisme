/**
 * Names of the levels of namespaces, as the interface writes them.
 *
 * Each engine tells the levels of its namespaces (`Capabilities`): a
 * database for MySQL, a schema for SQLite, a catalog then a schema for
 * DuckDB. The navigator and the completion name a namespace by its level,
 * with the article and the agreement its language asks for.
 */

import { i18n } from '@/i18n'

import type { Capabilities } from './generated/Capabilities'
import type { NamespaceLevel } from './generated/NamespaceLevel'

/**
 * How the interface writes a level.
 */
export interface LevelNames {
  /**
   * Name, in lowercase: `database`, `schema`.
   */
  name: string
  /**
   * Name after a demonstrative: `this database`, `this schema`.
   */
  this: string
  /**
   * Current one of the session, capitalized: `Current database`,
   * `Current schema`.
   */
  current: string
  /**
   * Absence of any, capitalized: `No database`, `No schema`.
   */
  none: string
}

const t = i18n.global.t

/**
 * Names of a level, in the language shown.
 *
 * @param level Level of namespaces.
 */
export function levelNames(level: NamespaceLevel): LevelNames {
  switch (level) {
    case 'database':
      return {
        name: t('levels.database.name'),
        this: t('levels.database.this'),
        current: t('levels.database.current'),
        none: t('levels.database.none'),
      }
    case 'schema':
      return {
        name: t('levels.schema.name'),
        this: t('levels.schema.this'),
        current: t('levels.schema.current'),
        none: t('levels.schema.none'),
      }
    case 'catalog':
      return {
        name: t('levels.catalog.name'),
        this: t('levels.catalog.this'),
        current: t('levels.catalog.current'),
        none: t('levels.catalog.none'),
      }
  }
}

/**
 * Level of the namespaces that hold the objects, the innermost one; a
 * database while the capabilities are unknown.
 *
 * @param capabilities Capabilities of the source, `null` while unknown.
 */
export function innerLevel(capabilities: Capabilities | null | undefined): NamespaceLevel {
  const levels = capabilities?.namespace_levels ?? []
  return levels[levels.length - 1] ?? 'database'
}
