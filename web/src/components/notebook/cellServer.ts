/**
 * Server of a SQL cell, as its editor and its exports read it: that of its
 * session once it is open; before, its connection as last detected, with the
 * lexical settings of a session without modes.
 */

import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'
import type { SourceInfo } from '@/api/generated/SourceInfo'
import type { ResultServer } from '@/components/result/resultExports'

/**
 * The file of the notebook, which its cells read, before a session opens on
 * it.
 */
const RESULTS_SERVER: ResultServer = {
  flavor: 'duckdb',
  version: '',
  ansi_quotes: true,
  no_backslash_escapes: true,
}

/**
 * Server of a cell, `null` while unknown.
 *
 * @param session Server of its session, `null` before it opens.
 * @param connection
 *     Its connection, absent as long as none is chosen; `'results'` for a cell
 *     that reads the results of the notebook.
 */
export function cellServer(
  session: SourceInfo | null,
  connection: ConnectionSummary | 'results' | undefined,
): ResultServer | null {
  if (connection === 'results') {
    return session ?? RESULTS_SERVER
  }
  const probe = connection?.probe
  if (session !== null || !probe) {
    return session
  }
  const { flavor, version } = probe
  const lineage = flavor === 'mysql' || flavor === 'mariadb'
  return {
    flavor,
    version,
    ansi_quotes: !lineage,
    no_backslash_escapes: !lineage && flavor !== 'clickhouse',
  }
}
