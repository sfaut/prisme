/**
 * Engine behind the source of a SQL cell, before any session: that of a
 * connection as last detected, or, for "Ce carnet", the one that holds the
 * results of the notebooks, which the server tells (`GET /api/engines`).
 */

import type { Flavor } from '@/api/generated/Flavor'
import type { NotebookSource } from '@/api/querySession'
import { useConnectionsStore } from '@/stores/connections'
import { useNotebooksStore } from '@/stores/notebooks'

/**
 * Engine of a source: its flavor and its version, `null` for that of the
 * notebooks, read only by a session.
 */
export interface SourceEngine {
  flavor: Flavor
  version: string | null
}

/**
 * Reads the engine of a source, for the component that shows it: `null` while
 * unknown, as that of a connection never opened.
 */
export function useSourceEngine(): (
  source: NotebookSource | null | undefined,
) => SourceEngine | null {
  const connections = useConnectionsStore()
  const notebooks = useNotebooksStore()
  return (source) => {
    if (source === 'results') {
      return notebooks.flavor === null ? null : { flavor: notebooks.flavor, version: null }
    }
    return connections.connections.find((connection) => connection.id === source)?.probe ?? null
  }
}
