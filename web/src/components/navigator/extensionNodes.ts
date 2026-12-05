/**
 * Nodes of the extensions of an engine, in the object navigator
 * (`docs/TODO-DUCKDB.md`, decisions 53 and 54): a folder **Extensions**
 * after the folder **Fichiers** of a source whose engine has extensions
 * (DuckDB), counting those installed, then every extension the engine knows,
 * those installed first, the others greyed.
 *
 * ```text
 * source
 * ├─ base…
 * ├─ Fichiers (1)
 * └─ Extensions (5)
 *    ├─ excel      ce0987fda4   (✓ chargée)
 *    ├─ json       intégrée     (✓ chargée)
 *    ├─ spatial    1a2b3c4d5e   (installée : LOAD)
 *    └─ vss                     (grisée : INSTALL)
 * ```
 *
 * The functions of this module do not depend on the display.
 */

import type { ExtensionInfo } from '@/api/generated/ExtensionInfo'
import type { ExtensionsList } from '@/api/generated/ExtensionsList'

import { type NavigatorNode, type Place, loadingNode } from './navigatorNodes'

/**
 * Sign of a loaded extension.
 */
const LOADED = {
  kind: 'loaded' as const,
  title: 'Chargée',
  description: 'L’extension est chargée dans le moteur',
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

/**
 * Folder **Extensions** of a source: `chargement…` until its list is read,
 * then every extension, the count of those installed in its label.
 *
 * @param connectionId Id of the connection.
 * @param list Extensions of the connection, `null` or `undefined` until read.
 */
export function extensionsFolder(
  connectionId: number,
  list: ExtensionsList | null | undefined,
): NavigatorNode {
  const place: Place = { connectionId, namespace: [] }
  const key = `folder:extensions:${connectionId}/`
  const node = { key, label: 'Extensions', entry: 'folder' as const, ...place }
  if (list === null || list === undefined) {
    return { ...node, isLeaf: false, children: [loadingNode(key, place)] }
  }
  const installed = list.extensions.filter((extension) => extension.state !== 'available')
  return {
    ...node,
    label: `Extensions (${installed.length})`,
    isLeaf: list.extensions.length === 0,
    children: list.extensions.map((extension) => extensionNode(place, extension, list.restricted)),
  }
}

/**
 * Node of an extension: its version, `intégrée` for one built into the
 * engine, its description as its comment, a sign once loaded.
 *
 * @param place Connection of the source.
 * @param extension Extension of the engine.
 * @param restricted Are the statements of the connection restricted?
 */
function extensionNode(place: Place, extension: ExtensionInfo, restricted: boolean): NavigatorNode {
  return {
    key: `extension:${place.connectionId}/${extension.name}`,
    label: extension.name,
    entry: 'extension',
    ...place,
    isLeaf: true,
    extension: {
      available: extension.state === 'available',
      statement: extensionStatement(extension, restricted),
    },
    ...(extension.built_in
      ? { note: 'intégrée' }
      : extension.version !== null && { note: extension.version }),
    ...(extension.state === 'loaded' && { marker: LOADED }),
    ...(extension.description !== '' && { comment: extension.description }),
  }
}
