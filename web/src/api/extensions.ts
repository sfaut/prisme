/**
 * Extensions of the engine of a connection
 * (`crates/server/src/navigator/extensions.rs`): every extension the engine
 * knows, whether the connection may install and load them, and the
 * statement that makes one usable. The request names the editor that reads
 * them, whose console receives its query. Their place in the interface is
 * still open (`docs/IDEAS-EXTENSIONS.md`).
 */

import { request } from './http'
import type { ExtensionInfo } from './generated/ExtensionInfo'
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

/**
 * Statement that makes an extension usable: `INSTALL` for one the engine
 * lacks, `LOAD` for one installed and not loaded; none for a loaded one,
 * nor on a connection whose statements are restricted to its allowed
 * folders, where the engine neither installs nor loads.
 *
 * @param extension Extension of the engine.
 * @param restricted Are the statements of the connection restricted?
 */
export function extensionStatement(extension: ExtensionInfo, restricted: boolean): string | null {
  if (restricted || extension.state === 'loaded') {
    return null
  }
  return `${extension.state === 'available' ? 'INSTALL' : 'LOAD'} ${extension.name}`
}
