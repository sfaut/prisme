/**
 * Object navigator: catalog of a connection, received progressively, and the
 * namespaces alone of a connection.
 *
 * The server sends one JSON line per message (`CatalogEvent`): the
 * databases, then the tables database by database, then the columns database
 * by database. Each message is passed on as soon as it is received, without
 * waiting for the end of the stream.
 */

import { ApiError, fetchApi, request, toApiError, unreachable } from './http'
import type { CatalogEvent } from './generated/CatalogEvent'
import type { NamespaceList } from './generated/NamespaceList'

/**
 * Reads the namespaces of a connection, without their objects, and the identity of its source.
 *
 * @param connectionId Id of the connection.
 * @throws {ApiError} If the connection to the target server fails.
 */
export async function fetchNamespaces(connectionId: number): Promise<NamespaceList> {
  return request<NamespaceList>('GET', `/api/connections/${connectionId}/namespaces`)
}

/**
 * Reads the catalog of a connection and passes on each message as soon as it arrives.
 *
 * @param connectionId Id of the connection.
 * @param onEvent Called for each message received.
 * @param editorId Editor that reads the catalog, whose console receives its
 *     queries; `null`, outside the editors.
 * @param database Another database of the server to read than the one the
 *     connection opens, for an engine that binds it to its connection;
 *     `null` for that one.
 * @throws {ApiError} If the connection to the target server fails.
 */
export async function streamCatalog(
  connectionId: number,
  onEvent: (event: CatalogEvent) => void,
  editorId: number | null = null,
  database: string | null = null,
): Promise<void> {
  const query = new URLSearchParams()
  if (editorId !== null) {
    query.set('editor', String(editorId))
  }
  if (database !== null) {
    query.set('database', database)
  }
  const search = query.size === 0 ? '' : `?${query}`
  const response = await fetchApi(`/api/connections/${connectionId}/catalog${search}`)
  if (!response.ok || response.body === null) {
    throw await toApiError(response)
  }
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
  let pending = ''
  for (;;) {
    const { value, done } = await reader.read().catch((failure: unknown) => {
      // The server stopped while it was sending the catalog.
      throw failure instanceof TypeError ? new ApiError(0, unreachable()) : failure
    })
    if (done) {
      break
    }
    pending += value
    const lines = pending.split('\n')
    // The last line can be incomplete: it waits for what follows.
    pending = lines.pop() ?? ''
    for (const line of lines) {
      if (line.trim() !== '') {
        onEvent(JSON.parse(line) as CatalogEvent)
      }
    }
  }
}
