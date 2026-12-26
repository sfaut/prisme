import { describe, expect, it } from 'vitest'

import type { Library } from '@/api/generated/Library'
import type { LibraryDocument } from '@/api/generated/LibraryDocument'

import {
  childFolders,
  folderCount,
  folderLabel,
  folderPath,
  isInside,
  searchWords,
  shownDocuments,
} from '../libraryView'

/**
 * Document of the library, saved at the root by default.
 */
function entry(id: number, name: string, changes: Partial<LibraryDocument> = {}): LibraryDocument {
  return {
    kind: 'editor',
    id,
    name,
    description: '',
    connection_id: null,
    folder_id: null,
    badges: [],
    saved: true,
    open: false,
    updated_at: '2026-12-01T00:00:00Z',
    purge_at: '',
    ...changes,
  }
}

const LIBRARY: Library = {
  folders: [
    { id: 2, parent_id: 1, name: 'Analyses' },
    { id: 3, parent_id: null, name: 'Exploitation' },
    { id: 1, parent_id: null, name: 'Ventes' },
  ],
  badges: [{ id: 10, name: 'Rapport', hue: 'blue' }],
  documents: [
    entry(1, 'Paniers', { folder_id: 2, description: 'Commandes abandonnées' }),
    entry(2, 'brouillon', { saved: false, purge_at: '2026-12-02T00:00:00Z' }),
    entry(3, 'Top clients', { folder_id: 2, badges: [10], connection_id: 7 }),
    entry(4, 'Matin'),
    entry(5, 'ouvert', { saved: false, open: true }),
  ],
}

const connectionName = (id: number | null): string => (id === 7 ? 'crm' : '')

describe('folders', () => {
  it('gives the path and the label of a folder', () => {
    expect(folderPath(LIBRARY.folders, 2).map((folder) => folder.id)).toEqual([1, 2])
    expect(folderPath(LIBRARY.folders, null)).toEqual([])
    expect(folderLabel(LIBRARY.folders, 2)).toBe('Ventes › Analyses')
    expect(folderLabel(LIBRARY.folders, null)).toBe('Mes documents')
  })

  it('lists the folders of a place and tells what is inside', () => {
    expect(childFolders(LIBRARY.folders, null).map((folder) => folder.name)).toEqual([
      'Exploitation',
      'Ventes',
    ])
    expect(isInside(LIBRARY.folders, 2, 1)).toBe(true)
    expect(isInside(LIBRARY.folders, 1, 1)).toBe(true)
    expect(isInside(LIBRARY.folders, 3, 1)).toBe(false)
    expect(isInside(LIBRARY.folders, null, 1)).toBe(false)
  })

  it('counts the saved documents of a folder and of its subfolders', () => {
    expect(folderCount(LIBRARY, 1)).toBe(2)
    expect(folderCount(LIBRARY, 3)).toBe(0)
    expect(folderCount(LIBRARY, null)).toBe(3)
  })
})

describe('shownDocuments', () => {
  const ids = (documents: LibraryDocument[]): number[] => documents.map((item) => item.id)

  it('shows the documents of a place', () => {
    expect(ids(shownDocuments(LIBRARY, { kind: 'folder', id: 2 }, '', connectionName))).toEqual([
      1, 3,
    ])
    expect(ids(shownDocuments(LIBRARY, { kind: 'folder', id: null }, '', connectionName))).toEqual([
      4,
    ])
    expect(ids(shownDocuments(LIBRARY, { kind: 'all' }, '', connectionName))).toEqual([1, 3, 4])
    expect(ids(shownDocuments(LIBRARY, { kind: 'drafts' }, '', connectionName))).toEqual([5, 2])
    expect(ids(shownDocuments(LIBRARY, { kind: 'badge', id: 10 }, '', connectionName))).toEqual([3])
  })

  it('searches every word in the name, description, badges and connection, accents ignored', () => {
    const search = (query: string): number[] =>
      ids(shownDocuments(LIBRARY, { kind: 'folder', id: 3 }, query, connectionName))
    expect(search('abandonnees')).toEqual([1])
    expect(search('rapport CRM')).toEqual([3])
    // Saved documents first, then drafts, each in the server's order.
    expect(search('o')).toEqual([1, 3, 2, 5])
    expect(search('   ')).toEqual([])
    expect(searchWords('  Éa  b ')).toEqual(['ea', 'b'])
  })
})
