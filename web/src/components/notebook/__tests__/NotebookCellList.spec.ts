import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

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

describe('NotebookCellList', () => {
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
