/**
 * Extensions of the engine of a connection, for the object navigator
 * (`crates/server/src/navigator/extensions.rs`): every extension the engine
 * knows, and whether the connection may install and load them. The request
 * names the editor whose navigator reads them, whose console receives its
 * query.
 */

import { request } from './http'
import type { ExtensionsList } from './generated/ExtensionsList'

/**
 * Extensions of the engine of a connection, those installed first.
 *
 * @param connectionId Id of the connection.
 * @param editorId Editor whose navigator reads them, `null` outside the editors.
 * @throws {ApiError} If the source cannot be reached.
 */
export function connectionExtensions(
  connectionId: number,
  editorId: number | null,
): Promise<ExtensionsList> {
  const editor = editorId === null ? '' : `?editor=${editorId}`
  return request<ExtensionsList>('GET', `/api/connections/${connectionId}/extensions${editor}`)
}
