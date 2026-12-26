/**
 * Server of a SQL cell, as its editor and its exports read it: that of its
 * session once it is open; before, the engine of its source (`cellEngine.ts`),
 * with the lexical settings of a session without modes.
 */

import type { SourceInfo } from '@/api/generated/SourceInfo'
import type { ResultServer } from '@/components/result/resultExports'

import type { SourceEngine } from './cellEngine'

/**
 * Server of a cell, `null` while unknown.
 *
 * @param session Server of its session, `null` before it opens.
 * @param engine Engine of its source, `null` while unknown.
 */
export function cellServer(
  session: SourceInfo | null,
  engine: SourceEngine | null,
): ResultServer | null {
  if (session !== null || engine === null) {
    return session
  }
  const { flavor, version } = engine
  const lineage = flavor === 'mysql' || flavor === 'mariadb'
  return {
    flavor,
    version: version ?? '',
    ansi_quotes: !lineage,
    no_backslash_escapes: !lineage && flavor !== 'clickhouse',
  }
}
