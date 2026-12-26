/**
 * Documents of the user (tabs at the top of the screen), whatever their kind
 * (`crates/server/src/documents.rs`). What a kind has of its own is in its
 * module: the SQL editors in `editors.ts`.
 */

import { request } from './http'
import type { OpenDocument } from './generated/OpenDocument'

/**
 * Open documents, in the order of the tabs.
 */
export async function listDocuments(): Promise<OpenDocument[]> {
  return request<OpenDocument[]>('GET', '/api/documents')
}

/**
 * Puts the open documents in the given order.
 *
 * @param ids Ids, from the first to the last.
 */
export async function reorderDocuments(ids: number[]): Promise<void> {
  await request('PUT', '/api/documents/order', { ids })
}

/**
 * Closes a document: a saved one stays in the library; a draft can be
 * reopened until its purge, unless it holds nothing (the server then deletes
 * it at once).
 *
 * @param id Id of the document.
 */
export async function closeDocument(id: number): Promise<void> {
  await request('DELETE', `/api/documents/${id}`)
}

/**
 * Reopens a closed document.
 *
 * @param id Id of the document.
 */
export async function reopenDocument(id: number): Promise<void> {
  await request('POST', `/api/documents/${id}/reopen`)
}
