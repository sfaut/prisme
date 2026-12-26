import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { useConnectionsStore } from '@/stores/connections'
import { useNotebooksStore } from '@/stores/notebooks'

import type { NotebookLinks } from '../cellLinks'
import NotebookCellList from '../NotebookCellList.vue'
import type { NotebookRuns } from '../notebookRuns'

/**
 * Text cell of the list.
 *
 * @param id Id of the cell, which makes its name.
 */
function cell(id: number): NotebookCell {
  return {
    id,
    kind: 'markdown',
    name: `cellule_${id}`,
    text: '',
    source: null,
    display: null,
  } as NotebookCell
}

beforeEach(() => {
  setActivePinia(createPinia())
})

describe('NotebookCellList', () => {
  it('tells the state, the rows and the engine of each cell', () => {
    const sql = (id: number, source: NotebookCell['source']) => ({
      ...cell(id),
      kind: 'sql' as const,
      source,
    })
    const [fresh, stale, unread] = [
      sql(1, { kind: 'notebook' }),
      sql(2, { kind: 'connection', connection_id: 7, namespace: [] }),
      sql(3, { kind: 'connection', connection_id: 8, namespace: [] }),
    ]
    useConnectionsStore().connections = [
      { id: 7, name: 'Origen', probe: { flavor: 'mariadb', version: '11.8.5-MariaDB' } },
      { id: 8, name: 'Jamais ouverte', probe: null },
    ] as ConnectionSummary[]
    useNotebooksStore().flavor = 'duckdb'
    const run = { row_count: 20000, columns: [{}], report: null, outcome: 'success' }
    const states: Record<number, string> = { 1: 'success', 2: 'outdated', 3: 'never' }
    const wrapper = mount(NotebookCellList, {
      props: {
        cells: [fresh, stale, unread, cell(4)],
        activeId: null,
        runs: { of: (id: number) => ({ run: id === 3 ? null : run }) } as unknown as NotebookRuns,
        links: {
          reads: () => [],
          stateOf: ({ id }: NotebookCell) => states[id],
        } as unknown as NotebookLinks,
      },
    })
    const rows = wrapper.findAll('li').map((row) => ({
      detail: row.find('.text-sm').text().replace(/\s/g, ' '),
      engine: row.find('.flavor-badge').exists() ? row.find('.flavor-badge').text() : null,
      dot: row.find('.rounded-full.size-2').exists(),
    }))
    expect(rows).toEqual([
      { detail: '20 000 lignes', engine: 'duckdb', dot: true },
      { detail: 'Pas à jour', engine: 'mariadb', dot: true },
      { detail: 'Jamais exécutée', engine: null, dot: true },
      { detail: 'Markdown', engine: null, dot: false },
    ])
  })

  it('keeps the same gap between the levels of the links, the last one shared beyond', () => {
    const cells = Array.from({ length: 13 }, (_, index) => cell(index + 1))
    const wrapper = mount(NotebookCellList, {
      props: {
        cells,
        activeId: null,
        runs: {} as NotebookRuns,
        // Each cell reads the first one.
        links: {
          reads: (id: number) => (id === 1 ? [] : [cells[0]]),
        } as unknown as NotebookLinks,
      },
    })
    const levels = wrapper
      .findAll('.arcs path')
      .map((arc) => Number(/Q([\d.]+) /.exec(arc.attributes('d')!)![1]))
    // 12 links, 10 levels, 3 pixels.
    const expected = Array.from({ length: 12 }, (_, index) => 27.5 - 3 * Math.min(index, 9))
    expect(levels).toEqual(expected)
    expect(wrapper.find('.arcs').attributes('width')).toBe('40')
  })

  it('lights the links of the cell under the pointer, else those of the active one', async () => {
    const cells = [cell(1), cell(2), cell(3), cell(4)]
    // 1 is read by 2, which 3 reads; 4 reads 1.
    const reads: Record<number, number[]> = { 2: [1], 3: [2], 4: [1] }
    const wrapper = mount(NotebookCellList, {
      props: {
        cells,
        activeId: 4,
        runs: {} as NotebookRuns,
        links: {
          reads: (id: number) => cells.filter((read) => reads[id]?.includes(read.id)),
        } as unknown as NotebookLinks,
      },
    })
    // Links at rest, then those lit: the last group is drawn above.
    const drawn = () => wrapper.findAll('.arcs g').map((group) => group.findAll('path').length)
    expect(wrapper.findAll('.arcs g')[1]!.classes()).toContain('stroke-primary')
    expect(drawn()).toEqual([2, 1])
    await wrapper.findAll('li')[1]!.trigger('pointerenter')
    expect(drawn()).toEqual([1, 2])
    await wrapper.find('ol').trigger('pointerleave')
    expect(drawn()).toEqual([2, 1])
  })

  it('moves the cell whose row is dragged to the place nearest to the pointer', async () => {
    const wrapper = mount(NotebookCellList, {
      props: {
        cells: [cell(1), cell(2), cell(3)],
        activeId: null,
        runs: {} as NotebookRuns,
        links: { reads: () => [] as NotebookCell[] } as unknown as NotebookLinks,
      },
    })
    const rows = wrapper.findAll('li')
    rows.forEach((row, index) => {
      row.element.getBoundingClientRect = () => new DOMRect(0, index * 32, 200, 32)
    })
    const marked = () => rows.map((row) => row.find('.drop-line').exists())
    await rows[0]!.trigger('dragstart')
    await rows[1]!.trigger('dragover', { clientY: 60 })
    expect(marked()).toEqual([false, false, true])
    await rows[2]!.trigger('dragover', { clientY: 95 })
    expect(rows[2]!.find('.drop-line').classes()).toContain('bottom-0')
    await rows[2]!.trigger('drop')
    await rows[0]!.trigger('dragend')
    expect(wrapper.emitted('move')).toEqual([[0, 3]])
    expect(marked()).toEqual([false, false, false])
  })
})
