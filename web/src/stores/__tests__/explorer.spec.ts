import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { useEditorDisplaysStore } from '../editorDisplays'
import { type ExplorerContent, useExplorerStore } from '../explorer'

vi.mock('@/api/editors', () => ({ saveEditorDisplay: async () => {} }))

beforeEach(() => {
  window.localStorage.clear()
  setActivePinia(createPinia())
})

afterEach(() => {
  window.localStorage.clear()
})

/**
 * Row 1 of a column, selected.
 */
const ROWS: ExplorerContent = {
  state: 'records',
  columns: 1,
  records: [{ row: 1, fields: [{ column: 'name', value: 'Ada' }] }],
}

/**
 * The same row, with another value.
 */
const OTHER_ROWS: ExplorerContent = {
  state: 'records',
  columns: 1,
  records: [{ row: 1, fields: [{ column: 'name', value: 'Grace' }] }],
}

describe('panel of an explorer', () => {
  it('starts closed, at the default width', () => {
    expect({ ...useExplorerStore().layoutOf(1) }).toEqual({ open: false, size: null })
  })

  it('is the panel of the display of its editor', () => {
    const explorer = useExplorerStore()
    explorer.layoutOf(1).open = true
    expect(useEditorDisplaysStore().displayOf(1).panels.explorer.open).toBe(true)
    expect(explorer.layoutOf(2).open).toBe(false)
  })

  it('forgets the content of the explorer of a closed editor', () => {
    const explorer = useExplorerStore()
    explorer.show(1, Symbol('grid'), ROWS)

    explorer.forget(1)

    expect(explorer.contentOf(1)).toEqual({ state: 'none' })
  })
})

describe('content of an explorer', () => {
  it('is that of the grid of its editor, withdrawn only by that grid', () => {
    const explorer = useExplorerStore()
    const first = Symbol('first grid')
    const second = Symbol('second grid')
    explorer.show(1, first, ROWS)
    explorer.show(2, second, OTHER_ROWS)

    expect(explorer.contentOf(1)).toEqual(ROWS)
    expect(explorer.contentOf(2)).toEqual(OTHER_ROWS)

    explorer.release(1, second)
    expect(explorer.contentOf(1)).toEqual(ROWS)
    explorer.release(1, first)
    expect(explorer.contentOf(1)).toEqual({ state: 'none' })
    expect(explorer.contentOf(2)).toEqual(OTHER_ROWS)
  })

  it('keeps its rows while the grid publishes the same ones again', () => {
    const explorer = useExplorerStore()
    const grid = Symbol('grid')
    explorer.show(1, grid, ROWS)
    const shown = explorer.contentOf(1)

    explorer.show(1, grid, structuredClone(ROWS))
    expect(explorer.contentOf(1)).toBe(shown)
    explorer.show(1, grid, OTHER_ROWS)
    expect(explorer.contentOf(1)).toEqual(OTHER_ROWS)
  })
})
