/**
 * Notebooks, saved on the server side (`crates/server/src/notebooks.rs`).
 * They are listed, ordered, closed and reopened as documents (`documents.ts`).
 */

import { request } from './http'
import type { Notebook } from './generated/Notebook'

/**
 * Creates an empty notebook, after the other documents.
 *
 * @param name Its name.
 */
export async function createNotebook(name: string): Promise<Notebook> {
  return request<Notebook>('POST', '/api/notebooks', { name })
}

/**
 * Renames a notebook.
 *
 * @param id Id of the notebook.
 * @param name New name, without forbidden character.
 */
export async function renameNotebook(id: number, name: string): Promise<void> {
  await request('PUT', `/api/notebooks/${id}`, { name })
}
