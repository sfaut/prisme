/**
 * Library of the documents: saved documents, their folders and badges, and the
 * drafts not purged yet (`crates/server/src/library.rs`).
 */

import { request } from './http'
import type { DocumentCard } from './generated/DocumentCard'
import type { FolderInput } from './generated/FolderInput'
import type { Library } from './generated/Library'
import type { LibraryFolder } from './generated/LibraryFolder'

/**
 * Folders, badges and documents of the user.
 */
export async function loadLibrary(): Promise<Library> {
  return request<Library>('GET', '/api/library')
}

/**
 * Saves the card of a document, open or closed; a draft becomes saved.
 *
 * @param id Id of the document.
 * @param card Name, description, folder and badges.
 */
export async function saveDocumentCard(id: number, card: DocumentCard): Promise<void> {
  await request('PUT', `/api/documents/${id}/save`, card)
}

/**
 * Takes a document out of the library: it becomes a draft again, purged after
 * the retention of the closed documents.
 *
 * @param id Id of the document.
 */
export async function unsaveDocument(id: number): Promise<void> {
  await request('DELETE', `/api/documents/${id}/save`)
}

/**
 * Creates a folder.
 *
 * @param folder Name and place.
 */
export async function createFolder(folder: FolderInput): Promise<LibraryFolder> {
  return request<LibraryFolder>('POST', '/api/library/folders', folder)
}

/**
 * Renames or moves a folder.
 *
 * @param id Id of the folder.
 * @param folder New name and place.
 */
export async function updateFolder(id: number, folder: FolderInput): Promise<void> {
  await request('PUT', `/api/library/folders/${id}`, folder)
}

/**
 * Deletes an empty folder.
 *
 * @param id Id of the folder.
 */
export async function deleteFolder(id: number): Promise<void> {
  await request('DELETE', `/api/library/folders/${id}`)
}
