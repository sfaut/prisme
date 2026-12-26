import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, reactive } from 'vue'

import { MYSQL_CAPABILITIES } from '@/api/__tests__/capabilities'
import type { CellLinks } from '@/api/generated/CellLinks'
import type { CellKind } from '@/api/generated/CellKind'
import type { NewCell } from '@/api/generated/NewCell'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'
import { useConnectionsStore } from '@/stores/connections'
import { useNotebookCellsStore } from '@/stores/notebookCells'
import { type NotebookEntry, useNotebooksStore } from '@/stores/notebooks'

import NotebookInsertLine from '../NotebookInsertLine.vue'
import NotebookPage from '../NotebookPage.vue'
import NotebookTitle from '../NotebookTitle.vue'
import { useCellLinks } from '../cellLinks'
import { useNotebookRuns } from '../notebookRuns'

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
  listLinks: vi.fn<() => Promise<CellLinks[]>>(async () => []),
}))
vi.mock('@/api/notebooks', () => ({ ...api, listRuns: async () => [], RUN_PAGE_ROWS: 10_000 }))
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
  const store = useNotebookCellsStore()
  await store.load(1)
  const Host = defineComponent(() => {
    const runs = useNotebookRuns(
      1,
      () => store.cells[1] ?? [],
      () => null,
    )
    const links = useCellLinks(1, () => store.cells[1] ?? [], runs.of)
    return () => h(NotebookPage, { notebook, active: true, runs, links })
  })
  const wrapper = mount(Host, { attachTo: document.body })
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

  it('folds a cell into its header, and joins the folded cells that follow one another', async () => {
    const { wrapper } = await mountPage([cell(1, 'markdown'), cell(2, 'sql'), cell(3, 'sql')])
    const page = wrapper.findComponent(NotebookPage)
    const joined = () =>
      wrapper.findAllComponents(NotebookInsertLine).map((line) => line.props('joined'))
    await wrapper.findAll('[aria-label="Replier la cellule"]')[1]!.trigger('click')
    await flushPromises()
    const second = () => wrapper.findAll('article')[1]!
    expect(second().find('.cm-editor').exists()).toBe(false)
    expect(second().text()).toContain('Exécuter')
    expect(joined()).toEqual([false, false, false, false])

    const all = (label: string) => page.findAll('button').find((button) => button.text() === label)!
    await all('Tout replier').trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.cm-editor')).toHaveLength(0)
    expect(joined()).toEqual([false, true, true, false])

    // Running a text cell shows its rendering; the others stay folded.
    const run = wrapper.findAll('article button').find((button) => button.text() === 'Exécuter')
    await run!.trigger('click')
    expect(wrapper.find('article .contain-layout').exists()).toBe(true)
    expect(joined()).toEqual([false, false, true, false])

    await all('Tout replier').trigger('click')
    await all('Tout déplier').trigger('click')
    expect(wrapper.findAll('[aria-label="Replier la cellule"]')).toHaveLength(3)
    wrapper.unmount()
  })

  it('unfolds a folded cell clicked anywhere in its header, but on a control', async () => {
    const { wrapper } = await mountPage([cell(1, 'markdown')])
    const header = wrapper.find('article header')
    const chevron = () => header.find('button').attributes('aria-expanded')
    await header.trigger('click')
    expect(chevron()).toBe('true')
    await header.find('button').trigger('click')
    expect(chevron()).toBe('false')
    await header.find('[aria-label="Renommer la cellule"]').trigger('click')
    await header.find('input').trigger('click')
    expect(chevron()).toBe('false')
    await header.trigger('click')
    expect(chevron()).toBe('true')
    // In a browser, the icon clicked has left the page when the header hears of it.
    const { element: button } = header.find('button')
    const icon = button.querySelector('svg')!
    icon.addEventListener('click', () => icon.remove(), { once: true })
    icon.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    button.prepend(icon)
    await flushPromises()
    expect(chevron()).toBe('false')
    wrapper.unmount()
  })

  it('tells the connection of a SQL cell and its engine, unfolded or folded', async () => {
    useConnectionsStore().connections = [
      {
        id: 4,
        name: 'Origen 2',
        probe: { flavor: 'mariadb', version: '11.8.3-MariaDB' },
        capabilities: MYSQL_CAPABILITIES,
      },
    ] as ConnectionSummary[]
    const sql = cell(1, 'sql')
    sql.source = { kind: 'connection', connection_id: 4, namespace: [] }
    const { wrapper } = await mountPage([sql, cell(2, 'sql')])
    const header = (index: number) => wrapper.findAll('article header')[index]!
    const list = header(0).find('[aria-label="Source"]')
    expect(list.text()).toMatch(/^Origen 2\s*mariadb$/)

    for (const fold of wrapper.findAll('[aria-label="Replier la cellule"]')) {
      await fold.trigger('click')
    }
    expect(header(0).find('[aria-label="Source"]').exists()).toBe(false)
    expect(header(0).text()).toMatch(/Origen 2\s*mariadb/)
    expect(header(1).text()).toContain('Choisir une source')
    expect(header(1).find('.flavor-badge').exists()).toBe(false)
    wrapper.unmount()
  })

  it('tells the engine of the notebooks for a cell that reads them, whichever it is', async () => {
    const own = cell(1, 'sql')
    own.source = { kind: 'notebook' }
    const { wrapper } = await mountPage([own])
    const source = () => wrapper.find('article header [aria-label="Source"]').text()
    expect(source()).toBe('Ce carnet')
    for (const flavor of ['duckdb', 'sqlite'] as const) {
      useNotebooksStore().flavor = flavor
      await flushPromises()
      expect(source()).toMatch(new RegExp(`^Ce carnet\\s*${flavor}$`))
    }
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

  it('asks before renaming or deleting a cell that another one reads', async () => {
    api.listLinks.mockResolvedValue([{ cell_id: 2, reads: [1], writes: false }])
    const { wrapper } = await mountPage([cell(1, 'sql'), cell(2, 'sql')])
    const names = wrapper.findAllComponents(NotebookTitle)
    names[1]!.vm.$emit('rename', 'clients')
    await flushPromises()
    expect(document.body.textContent).toContain('cellule_2 lit cette cellule sous son nom actuel')
    expect(api.renameCell).not.toHaveBeenCalled()
    const button = [...document.querySelectorAll('[role="dialog"] button')].find(
      (candidate) => candidate.textContent.trim() === 'Renommer',
    ) as HTMLElement
    button.click()
    await flushPromises()
    expect(api.renameCell).toHaveBeenCalledWith(1, 1, 'clients')
    // Nothing reads the second one.
    names[2]!.vm.$emit('rename', 'pays')
    await flushPromises()
    expect(api.renameCell).toHaveBeenLastCalledWith(1, 2, 'pays')
    await wrapper.find('[aria-label="Supprimer la cellule"]').trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('la lit et ne pourra plus s’exécuter sans elle')
    wrapper.unmount()
  })

  it('names the cells that write before the whole notebook runs', async () => {
    api.listLinks.mockResolvedValue([{ cell_id: 2, reads: [], writes: true }])
    const { wrapper } = await mountPage([cell(1, 'markdown', '# Ventes'), cell(2, 'sql', 'DELETE')])
    const launch = wrapper.findAll('button').find((button) => button.text() === 'Tout exécuter')
    await launch!.trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('cellule_2 écrit en dehors du carnet')
    expect(wrapper.findAll('.cm-editor')).toHaveLength(2)
    const button = [...document.querySelectorAll('[role="dialog"] button')].find(
      (candidate) => candidate.textContent.trim() === 'Tout exécuter',
    ) as HTMLElement
    button.click()
    await flushPromises()
    // The text cell shows its rendering alone.
    expect(wrapper.findAll('.cm-editor')).toHaveLength(1)
    wrapper.unmount()
  })
})
