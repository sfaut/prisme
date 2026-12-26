import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

import type { NotebookCell } from '@/api/generated/NotebookCell'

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
