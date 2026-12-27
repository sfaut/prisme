import { flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'

import type { CellRun } from '@/api/generated/CellRun'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { useNotebookCellsStore } from '@/stores/notebookCells'

import { useCellLinks } from '../cellLinks'
import { drawnCell, ranCell } from '../chartSource'

const api = vi.hoisted(() => ({
  listCells: vi.fn<() => Promise<NotebookCell[]>>(),
  insertCell: vi.fn<(id: number, cell: object) => Promise<NotebookCell>>(),
  renameCell: vi.fn<(id: number, cell: number, name: string) => Promise<string>>(),
  saveCellText: vi.fn<() => Promise<void>>(async () => {}),
  listLinks: vi.fn<() => Promise<never[]>>(async () => []),
}))
vi.mock('@/api/notebooks', async (original) => ({ ...(await original<object>()), ...api }))

/**
 * Cell of a notebook.
 *
 * @param id Id of the cell.
 * @param kind Its kind.
 * @param name Its name.
 * @param text Its text.
 */
function cell(id: number, kind: NotebookCell['kind'], name: string, text = ''): NotebookCell {
  return {
    id,
    kind,
    name,
    text,
    source: kind === 'sql' ? { kind: 'notebook' } : null,
    display: null,
  }
}

beforeEach(() => setActivePinia(createPinia()))

describe('drawnCell', () => {
  it('finds the SQL cell of a chart by its name, whatever its case', () => {
    const cells = [cell(1, 'sql', 'Ventes'), cell(2, 'markdown', 'notes')]
    expect(drawnCell(cell(3, 'chart', 'a', 'VENTES'), cells)?.id).toBe(1)
    expect(drawnCell(cell(3, 'chart', 'a', 'notes'), cells)).toBeNull()
    expect(drawnCell(cell(3, 'chart', 'a'), cells)).toBeNull()
    expect(ranCell(cells[0]!, cells)).toBe(cells[0])
  })
})

describe('a chart cell', () => {
  it('has the state of the cell it draws, and says why it is out of date', async () => {
    const cells = [cell(1, 'sql', 'ventes', 'SELECT 2'), cell(2, 'chart', 'courbe', 'ventes')]
    const run = { id: 9, cell_id: 1, text: 'SELECT 1', reads: [] } as unknown as CellRun
    const scope = effectScope()
    const links = scope.run(() =>
      useCellLinks(
        1,
        () => cells,
        (id) => (id === 1 ? { state: 'success', run } : { state: 'never', run: null }),
      ),
    )!
    await flushPromises()
    expect(links.stateOf(cells[1]!)).toBe('outdated')
    expect(links.outdatedOf(cells[1]!)).toEqual({ kind: 'drawn', name: 'ventes' })
    expect(links.stateOf(cell(3, 'chart', 'vide'))).toBe('never')
    scope.stop()
  })

  it('starts on the nearest SQL cell above, and follows its name', async () => {
    api.listCells.mockResolvedValue([
      cell(1, 'sql', 'clients'),
      cell(2, 'sql', 'ventes'),
      cell(3, 'sql', 'fin'),
    ])
    api.insertCell.mockResolvedValue(cell(4, 'chart', 'cellule_4'))
    api.renameCell.mockResolvedValue('ventes 2026')
    const store = useNotebookCellsStore()
    await store.load(1)
    await store.insert(1, 2, 'chart')
    const chart = store.cells[1]![2]!
    expect(chart.text).toBe('ventes')
    await store.rename(1, store.cells[1]![1]!, 'ventes 2026')
    expect(chart.text).toBe('ventes 2026')
  })
})
