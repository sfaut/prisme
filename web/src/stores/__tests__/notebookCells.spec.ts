import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { CellKind } from '@/api/generated/CellKind'
import type { NotebookCell } from '@/api/generated/NotebookCell'

import { cellDisplay, defaultCellName, useNotebookCellsStore } from '../notebookCells'

const api = vi.hoisted(() => ({
  listCells: vi.fn<() => Promise<NotebookCell[]>>(),
  insertCell: vi.fn<(id: number, cell: unknown) => Promise<NotebookCell>>(),
  reorderCells: vi.fn<(id: number, ids: number[]) => Promise<void>>(async () => {}),
  deleteCell: vi.fn<() => Promise<void>>(async () => {}),
  renameCell: vi.fn<(id: number, cellId: number, name: string) => Promise<string>>(),
  saveCellText: vi.fn<(id: number, cellId: number, text: string) => Promise<void>>(async () => {}),
  saveCellDisplay: vi.fn<() => Promise<void>>(async () => {}),
  changeCellSource: vi.fn<() => Promise<void>>(async () => {}),
}))
vi.mock('@/api/notebooks', () => api)

/**
 * Cell of the server.
 *
 * @param id Id of the cell.
 * @param kind What its text is.
 */
function cell(id: number, kind: CellKind = 'markdown'): NotebookCell {
  return {
    id,
    kind,
    name: `cellule_${id}`,
    text: '',
    source: kind === 'sql' ? { kind: 'connection', connection_id: 4, namespace: ['shop'] } : null,
    display: null,
  }
}

/**
 * Store whose notebook 1 has the cells 1 (SQL), 2 and 3.
 */
async function loaded() {
  api.listCells.mockResolvedValue([cell(1, 'sql'), cell(2), cell(3)])
  const store = useNotebookCellsStore()
  await store.load(1)
  return store
}

/**
 * Ids of the cells of the notebook 1, in their order.
 */
function order(store: ReturnType<typeof useNotebookCellsStore>): number[] {
  return store.cells[1]!.map((entry) => entry.id)
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
})

describe('cells of a notebook', () => {
  it('inserts a SQL cell with the source of the one above', async () => {
    const store = await loaded()
    api.insertCell.mockResolvedValue(cell(9, 'sql'))
    await store.insert(1, 2, 'sql')
    expect(order(store)).toEqual([1, 2, 9, 3])
    expect(api.insertCell).toHaveBeenCalledWith(1, {
      kind: 'sql',
      position: 2,
      word: 'cellule_',
      source: { kind: 'connection', connection_id: 4, namespace: ['shop'] },
    })

    await store.insert(1, 0, 'sql')
    expect(api.insertCell.mock.lastCall?.[1]).toMatchObject({ source: { connection_id: null } })
  })

  it('moves a cell, and takes back the order of the server when it refuses', async () => {
    const store = await loaded()
    await store.move(1, 0, 3)
    expect(order(store)).toEqual([2, 3, 1])
    expect(api.reorderCells).toHaveBeenLastCalledWith(1, [2, 3, 1])

    // Dropped where it already is: nothing to save.
    await store.move(1, 1, 2)
    expect(api.reorderCells).toHaveBeenCalledTimes(1)

    api.reorderCells.mockRejectedValueOnce(new Error('refused'))
    await store.move(1, 2, 0)
    expect(order(store)).toEqual([1, 2, 3])
  })

  it('keeps the former name and the former source when the server refuses', async () => {
    const store = await loaded()
    const first = store.cells[1]![0]!
    api.renameCell.mockRejectedValueOnce(new Error('refused'))
    await store.rename(1, first, 'clients')
    expect(first.name).toBe('cellule_1')
    api.renameCell.mockResolvedValueOnce('clients')
    await store.rename(1, first, ' clients ')
    expect(first.name).toBe('clients')

    api.changeCellSource.mockRejectedValueOnce(new Error('refused'))
    await store.setSource(1, first, { kind: 'notebook' })
    expect(first.source).toMatchObject({ connection_id: 4 })
  })

  it('saves the text and the display that wait when the notebook closes', async () => {
    const store = await loaded()
    const [first, second] = store.cells[1]!
    store.setText(first!, 'SELECT 1')
    store.changeDisplay(second!, { view: 'result' })
    expect(api.saveCellText).not.toHaveBeenCalled()
    await store.flush(1)
    expect(api.saveCellText).toHaveBeenCalledWith(1, 1, 'SELECT 1', { keepalive: false })
    expect(api.saveCellDisplay).toHaveBeenCalledTimes(1)
    expect(cellDisplay(second!)).toMatchObject({ view: 'result', sql_height: null })
  })

  it('deletes a cell, whose waiting changes are dropped', async () => {
    const store = await loaded()
    store.setText(store.cells[1]![1]!, 'text')
    await store.remove(1, 2)
    await store.flush(1)
    expect(order(store)).toEqual([1, 3])
    expect(api.saveCellText).not.toHaveBeenCalled()
  })

  it('names a cell by default after its id', () => {
    expect(defaultCellName(cell(12))).toBe('cellule_12')
  })
})
