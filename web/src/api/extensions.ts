/**
 * Extensions of the engine of a connection
 * (`crates/server/src/navigator/extensions.rs`): every extension the engine
 * knows, whether the connection may install and load them, and the
 * statement that makes one usable. The request names the editor that reads
 * them, whose console receives its query.
 *
 * Nothing in the interface uses this module yet. A first display, a folder
 * **Extensions** in the object navigator under a DuckDB source, was
 * withdrawn on 2026-12-05: the navigator shows the objects of the
 * databases, and every engine has extensions (MySQL and MariaDB plugins,
 * PostgreSQL extensions, SQLite loadable extensions), so their display
 * waits for a place common to the engines, probably that of their settings
 * (`docs/IDEAS-EXTENSIONS.md`, `docs/IDEAS-SETTINGS.md`). This module, the
 * `extensions` store (`web/src/stores/extensions.ts`) and the route stay
 * for that place.
 *
 * Reuse, once the place is chosen:
 *
 * - read the list with the store (`useExtensionsStore().load`), when the
 *   source of the editor opens and on **Rafraîchir**, and show it from
 *   `extensionsOf`: the extensions installed first, with their version
 *   (`intégrée` for a built-in one) and a sign once loaded, the others
 *   greyed, their description beside them;
 * - on a line, the gesture writes `extensionStatement` after the last query
 *   of the editor and runs it (`appendAndRun` of `EditorView.vue`), then
 *   reads the list again once its batch is over, so the new state shows
 *   without **Rafraîchir**;
 * - the withdrawn display does all this in the commits 2daeb29 (folder,
 *   nodes, gesture) and 878bbcf (reading again after the gesture), to take
 *   back from rather than rewrite.
 *
 * Only DuckDB has a reader today (`Capabilities::extensions`); the other
 * engines answer 404 until their connector reads its extensions.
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
