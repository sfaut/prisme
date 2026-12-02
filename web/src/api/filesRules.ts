/**
 * Rules of the databases of a source held in files, as its engine gives
 * them (`Capabilities.files`): name of the main database, names reserved,
 * databases attached at most, case of the names. The connection form, the
 * navigator and the window that attaches a database check the names with
 * them, as the server does, without testing an engine themselves.
 */

import type { EngineInfo } from './generated/EngineInfo'
import type { Engine } from './generated/Engine'
import type { FilesRules } from './generated/FilesRules'

/**
 * Rules of the engine `engine`, `null` while the engines are not read or
 * for an engine of another family.
 *
 * @param engines Engines of Prisme, `null` until read.
 * @param engine Engine of the connection.
 */
export function filesRulesOf(engines: EngineInfo[] | null, engine: Engine): FilesRules | null {
  return engines?.find((info) => info.engine === engine)?.capabilities.files ?? null
}

/**
 * Are `a` and `b` the same name of a database for the engine?
 *
 * @param rules Rules of the engine.
 * @param a A name.
 * @param b Another name.
 */
export function sameName(rules: FilesRules, a: string, b: string): boolean {
  return rules.names_ignore_case ? a.toLowerCase() === b.toLowerCase() : a === b
}

/**
 * Is `name` that of the main database?
 *
 * @param rules Rules of the engine.
 * @param name Name of a database.
 */
export function isMainName(rules: FilesRules, name: string): boolean {
  return sameName(rules, name, rules.main_name)
}

/**
 * Is `name` taken by the engine, for the main database or for none?
 *
 * @param rules Rules of the engine.
 * @param name Name of a database.
 */
export function isTakenName(rules: FilesRules, name: string): boolean {
  return (
    isMainName(rules, name) || rules.reserved_names.some((taken) => sameName(rules, name, taken))
  )
}
