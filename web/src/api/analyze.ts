/**
 * Analysis of the editor's text by the server: queries of the text and
 * syntax errors.
 */

import { request } from './http'
import type { Analysis } from './generated/Analysis'
import type { AnalyzeRequest } from './generated/AnalyzeRequest'
import type { DialectOptions } from './generated/DialectOptions'
import type { Flavor } from './generated/Flavor'

/**
 * Analyses the editor's text.
 *
 * @param sql Whole text of the editor.
 * @param flavor Flavor of the server, which sets the dialect of the analysis.
 * @param options
 *     Lexical settings of the session: double quotes delimit names under
 *     `ANSI_QUOTES`, the backslash escapes nothing under
 *     `NO_BACKSLASH_ESCAPES`.
 * @param singleResult Is the text that of a cell of a notebook, which has one result?
 */
export function analyzeSql(
  sql: string,
  flavor: Flavor,
  options: DialectOptions,
  singleResult = false,
): Promise<Analysis> {
  const body: AnalyzeRequest = { sql, flavor, single_result: singleResult, ...options }
  return request('POST', '/api/analyze', body, { sync: false })
}
