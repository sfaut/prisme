import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'
import type { NewCell } from '@/api/generated/NewCell'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { NotebookEntry } from '@/stores/notebooks'

import NotebookInsertLine from '../NotebookInsertLine.vue'
import NotebookPage from '../NotebookPage.vue'

const api = vi.hoisted(() => ({
  listCells: vi.fn<() => Promise<NotebookCell[]>>(),
  insertCell: vi.fn<(id: number, cell: NewCell) => Promise<NotebookCell>>(),
  reorderCells: vi.fn<(id: number, ids: number[]) => Promise<void>>(async () => {}),
  deleteCell: vi.fn<(id: number, cellId: number) => Promise<void>>(async () => {}),
  renameCell: vi.fn<(id: number, cellId: number, name: string) => Promise<string>>(),
  saveCellText: vi.fn<() => Promise<void>>(async () => {}),
  saveCellDisplay: vi.fn<() => Promise<void>>(async () => {}),
  saveNotebookDisplay: vi.fn<() => Promise<void>>(async () => {}),
  changeCellSource: vi.fn<() => Promise<void>>(async () => {}),
  createNotebook: vi.fn<() => Promise<void>>(async () => {}),
  renameNotebook: vi.fn<() => Promise<void>>(async () => {}),
}))
vi.mock('@/api/notebooks', () => api)
vi.mock('@/api/analyze', () => ({ analyzeSql: async () => ({ statements: [], errors: [] }) }))

/**
 * Cell of the server.
 *
 * @param id Id of the cell.
 * @param kind What its text is.
 * @param text Its text.
 */
function cell(id: number, kind: CellKind, text = ''): NotebookCell {
  return {
    id,
    kind,
    name: `cellule_${id}`,
    text,
    source: kind === 'sql' ? { kind: 'connection', connection_id: null, namespace: [] } : null,
    display: null,
  }
}

/**
 * Page of a notebook with the given cells.
 *
 * @param cells Cells of the notebook.
 */
async function mountPage(cells: NotebookCell[]) {
  api.listCells.mockResolvedValue(cells)
  const notebook: NotebookEntry = reactive({
    kind: 'notebook',
    id: 1,
    name: 'Ventes',
    saved: false,
    display: null,
  })
  const wrapper = mount(NotebookPage, {
    attachTo: document.body,
    props: { notebook, active: true },
  })
  await flushPromises()
  return { wrapper, notebook }
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
  Element.prototype.scrollIntoView = () => {}
  Element.prototype.scrollTo = () => {}
})

describe('NotebookPage', () => {
  it('offers the three kinds in an empty notebook, and inserts the one chosen', async () => {
    const { wrapper, notebook } = await mountPage([])
    const line = wrapper.findComponent(NotebookInsertLine)
    expect(line.attributes('data-alone')).toBe('true')
    api.insertCell.mockResolvedValue(cell(7, 'markdown'))
    await line.findAll('button')[1]!.trigger('click')
    await flushPromises()
    expect(api.insertCell.mock.lastCall?.[1]).toMatchObject({ kind: 'markdown', position: 0 })
    expect(notebook.display?.active_cell).toBe(7)
    expect(wrapper.find('article').attributes('aria-label')).toBe('cellule_7')
    expect(document.activeElement?.classList.contains('cm-content')).toBe(true)
    wrapper.unmount()
  })

  it('shows the rendering of a text cell alone once run', async () => {
    const { wrapper } = await mountPage([cell(1, 'markdown', '# Ventes')])
    const editors = () => wrapper.findAll('.cm-editor').length
    expect(editors()).toBe(1)
    const run = wrapper.findAll('article button').find((button) => button.text() === 'Exécuter')
    await run!.trigger('click')
    expect(editors()).toBe(0)
    const host = wrapper.find('.contain-layout > div').element
    expect(host.shadowRoot?.querySelector('h1')?.textContent).toBe('Ventes')
    wrapper.unmount()
  })

  it('moves a cell by the arrows of its spine', async () => {
    const { wrapper } = await mountPage([cell(1, 'markdown'), cell(2, 'html'), cell(3, 'sql')])
    const spine = () => wrapper.findAll('[aria-label="Déplacer la cellule"]')
    await spine()[0]!.trigger('keydown', { key: 'ArrowDown' })
    expect(api.reorderCells).toHaveBeenLastCalledWith(1, [2, 1, 3])
    await spine()[0]!.trigger('keydown', { key: 'ArrowUp' })
    expect(api.reorderCells).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })

  it('drops a dragged cell on the line nearest to the pointer', async () => {
    const { wrapper } = await mountPage([cell(1, 'markdown'), cell(2, 'html')])
    wrapper.findAll('article').forEach((article, index) => {
      article.element.getBoundingClientRect = () => new DOMRect(0, index * 100, 100, 80)
    })
    const page = wrapper.find('.bg-surface-sunken')
    await wrapper.find('[draggable]').trigger('dragstart')
    await page.trigger('dragover', { clientY: 170 })
    expect(
      wrapper.findAllComponents(NotebookInsertLine).map((line) => line.props('target')),
    ).toEqual([false, false, true])
    await page.trigger('drop')
    await page.trigger('dragend')
    expect(api.reorderCells).toHaveBeenCalledWith(1, [2, 1])
    wrapper.unmount()
  })

  it('deletes a cell once confirmed', async () => {
    const { wrapper } = await mountPage([cell(1, 'sql')])
    await wrapper.find('[aria-label="Supprimer la cellule"]').trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('Supprimer la cellule « cellule_1 » ?')
    expect(api.deleteCell).not.toHaveBeenCalled()
    const confirm = [...document.querySelectorAll<HTMLButtonElement>('footer button')].at(-1)!
    confirm.click()
    await flushPromises()
    expect(api.deleteCell).toHaveBeenCalledWith(1, 1)
    expect(wrapper.findAll('article')).toHaveLength(0)
    wrapper.unmount()
  })

  it('sets the height of the SQL by the line under it, and gives back the automatic one', async () => {
    const { wrapper } = await mountPage([cell(1, 'sql')])
    const line = wrapper.find('[aria-label="Hauteur du SQL de cellule_1"]')
    await line.trigger('keydown', { key: 'ArrowDown' })
    const area = () => wrapper.find('.sql-area').attributes()
    expect(area().style).toMatch(/height: \d+px/)
    await line.trigger('dblclick')
    expect(area()['data-auto']).toBe('true')
    wrapper.unmount()
  })
})
