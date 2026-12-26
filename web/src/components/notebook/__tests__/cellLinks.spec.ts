import { describe, expect, it } from 'vitest'

import type { CellRun } from '@/api/generated/CellRun'
import type { NotebookCell } from '@/api/generated/NotebookCell'

import { outdated, readingOrder } from '../cellLinks'

/**
 * Cell on the notebook, whose text is its name.
 *
 * @param id Id of the cell.
 */
function cell(id: number): NotebookCell {
  const name = `cellule_${id}`
  return { id, kind: 'sql', name, text: name, source: { kind: 'notebook' }, display: null }
}

/**
 * Run of a cell on the notebook.
 *
 * @param id Id of the run.
 * @param cellId Id of the cell.
 * @param reads Cells read, with their runs.
 */
function run(id: number, cellId: number, reads: CellRun['reads'] = []): CellRun {
  return {
    id,
    cell_id: cellId,
    text: `cellule_${cellId}`,
    on_notebook: true,
    connection_id: null,
    chosen: [],
    reads,
  } as unknown as CellRun
}

describe('outdated', () => {
  const cells = [cell(1), cell(2)]
  const own = run(20, 2, [{ cell_id: 1, run_id: 10 }])

  it('follows the runs of the cells read', () => {
    expect(outdated(cells[1]!, own, cells, () => run(10, 1))).toBeNull()
    expect(outdated(cells[1]!, own, cells, () => run(11, 1))).toEqual({
      kind: 'read',
      name: 'cellule_1',
    })
  })

  it('follows the text, the source and the namespace of the cell', () => {
    const why = (change: Partial<NotebookCell>, of = own) =>
      outdated({ ...cells[1]!, ...change }, of, cells, () => run(10, 1))?.kind
    expect(why({ text: 'SELECT 2' })).toBe('text')
    const source = { kind: 'connection' as const, connection_id: 4, namespace: ['shop'] }
    expect(why({ source })).toBe('source')
    const former = { ...own, on_notebook: false, connection_id: 4 }
    expect(why({ source }, former)).toBe('namespace')
    expect(why({ source }, { ...former, chosen: ['shop'] })).toBeUndefined()
  })
})

describe('readingOrder', () => {
  it('puts a cell after those it reads, and ends on a cycle', () => {
    const reads: Record<number, number[]> = { 1: [3], 2: [], 3: [4], 4: [] }
    expect(readingOrder([1, 2, 3, 4], (id) => reads[id]!)).toEqual([4, 3, 1, 2])
    expect(readingOrder([1, 2], (id) => [3 - id])).toEqual([2, 1])
  })
})
