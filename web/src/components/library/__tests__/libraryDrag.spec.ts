import { describe, expect, it } from 'vitest'

import type { Library } from '@/api/generated/Library'

import { canDrop } from '../libraryDrag'

const LIBRARY: Library = {
  folders: [
    { id: 1, parent_id: null, name: 'Ventes' },
    { id: 2, parent_id: 1, name: 'Analyses' },
    { id: 3, parent_id: null, name: 'Exploitation' },
  ],
  badges: [],
  documents: [
    {
      kind: 'editor',
      id: 7,
      name: 'Top',
      description: '',
      connection_id: null,
      folder_id: 2,
      badges: [],
      saved: true,
      open: false,
      updated_at: '',
      purge_at: '',
    },
    {
      kind: 'editor',
      id: 8,
      name: 'Brouillon',
      description: '',
      connection_id: null,
      folder_id: null,
      badges: [],
      saved: false,
      open: true,
      updated_at: '',
      purge_at: '',
    },
  ],
}

describe('canDrop', () => {
  it('moves a saved document to another folder or to the root', () => {
    expect(canDrop(LIBRARY, { kind: 'document', id: 7 }, 3)).toBe(true)
    expect(canDrop(LIBRARY, { kind: 'document', id: 7 }, null)).toBe(true)
    expect(canDrop(LIBRARY, { kind: 'document', id: 7 }, 2)).toBe(false)
    expect(canDrop(LIBRARY, { kind: 'document', id: 8 }, 3)).toBe(false)
  })

  it('never moves a folder into itself nor into one of its subfolders', () => {
    expect(canDrop(LIBRARY, { kind: 'folder', id: 1 }, 3)).toBe(true)
    expect(canDrop(LIBRARY, { kind: 'folder', id: 2 }, null)).toBe(true)
    expect(canDrop(LIBRARY, { kind: 'folder', id: 1 }, 1)).toBe(false)
    expect(canDrop(LIBRARY, { kind: 'folder', id: 1 }, 2)).toBe(false)
    expect(canDrop(LIBRARY, { kind: 'folder', id: 1 }, null)).toBe(false)
    expect(canDrop(LIBRARY, null, 3)).toBe(false)
  })
})
