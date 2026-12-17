import { EditorView } from '@codemirror/view'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

import { mount } from '@vue/test-utils'

import { type ExplorerContent, useExplorerStore } from '@/stores/explorer'
import { useUserDisplayStore } from '@/stores/userDisplay'

import ExplorerPanel from '../ExplorerPanel.vue'

beforeEach(() => {
  localStorage.clear()
  setActivePinia(createPinia())
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

/**
 * Rows 3 and 4 of a selection over two columns, a value on two lines and a
 * NULL.
 */
const RECORDS: ExplorerContent = {
  state: 'records',
  columns: 2,
  records: [
    {
      row: 3,
      fields: [
        { column: 'note', value: '5' },
        { column: 'comment', value: 'Fast delivery.\nAs described.' },
      ],
    },
    { row: 4, fields: [{ column: 'note', value: null }] },
  ],
}

/**
 * Mounts the explorer of editor 1, open.
 */
function mountExplorer() {
  const explorer = useExplorerStore()
  explorer.layoutOf(1).open = true
  const wrapper = mount(ExplorerPanel, { props: { editorId: 1 }, attachTo: document.body })
  return { explorer, wrapper }
}

/**
 * Text of the explorer's editor.
 *
 * @param wrapper Mounted explorer.
 */
function editorText(wrapper: ReturnType<typeof mountExplorer>['wrapper']): string {
  return EditorView.findFromDOM(
    wrapper.find('.cm-editor').element as HTMLElement,
  )!.state.doc.toString()
}

/**
 * Position of the cursor in the explorer's editor.
 *
 * @param wrapper Mounted explorer.
 */
function cursor(wrapper: ReturnType<typeof mountExplorer>['wrapper']): number {
  return EditorView.findFromDOM(wrapper.find('.cm-editor').element as HTMLElement)!.state.selection
    .main.head
}

describe('ExplorerPanel', () => {
  it('shows only what the grid of its own editor publishes', async () => {
    const { explorer, wrapper } = mountExplorer()
    explorer.show(2, Symbol('grid'), RECORDS)
    await nextTick()
    expect(wrapper.find('.data-explorer-message').text()).toBe(
      'Sélectionnez des valeurs dans la grille.',
    )
    explorer.show(1, Symbol('grid'), RECORDS)
    await nextTick()
    expect(wrapper.find('.data-explorer-message').exists()).toBe(false)
    expect(wrapper.find('.data-records').exists()).toBe(true)
    wrapper.unmount()
  })

  it('shows the selected rows as text, one paragraph per cell', async () => {
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), RECORDS)
    await nextTick()
    expect(wrapper.text()).toContain('2 lignes · 2 colonnes')
    const rows = wrapper.findAll('.data-record')
    expect(rows.map((row) => row.find('.data-record-row').text())).toEqual(['3', '4'])
    expect(rows[0]!.findAll('.data-record-column').map((name) => name.text())).toEqual([
      'note',
      'comment',
    ])
    // The line break of the value is kept, NULL is marked as in the grid.
    expect(rows[0]!.findAll('.data-record-text')[1]!.element.textContent).toBe(
      'Fast delivery.\nAs described.',
    )
    expect(rows[1]!.find('.data-record-null').text()).toBe('NULL')
    // The buttons of JSON and XML have nothing to do on text.
    expect(wrapper.find('[aria-label="Rechercher"]').exists()).toBe(false)
    wrapper.unmount()
  })

  it('copies the rows as text, each under its separator', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>(async () => {})
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), RECORDS)
    await nextTick()
    await wrapper.find('[aria-label="Copier les valeurs"]').trigger('click')
    expect(writeText).toHaveBeenCalledWith(
      [
        '******** Ligne No 3 ********',
        'note: 5',
        'comment: Fast delivery.',
        'As described.',
        '******** Ligne No 4 ********',
        'note: NULL',
      ].join('\n'),
    )
    wrapper.unmount()
  })

  it('cuts a long value, shown whole by « Voir plus »', async () => {
    // Every paragraph goes past its six lines, measured as soon as observed.
    vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(100)
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(private readonly callback: ResizeObserverCallback) {}
        observe(target: Element): void {
          this.callback([{ target } as ResizeObserverEntry], this as unknown as ResizeObserver)
        }
        unobserve(): void {}
        disconnect(): void {}
      },
    )
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), RECORDS)
    await nextTick()
    await nextTick()
    const text = () => wrapper.findAll('.data-record-text')[1]!
    const more = () => wrapper.findAll('.data-record-more')[1]!
    expect(text().classes()).toContain('cut')
    expect(more().text()).toBe('Voir plus')
    await more().trigger('click')
    expect(text().classes()).not.toContain('cut')
    expect(more().text()).toBe('Voir moins')
    expect(more().attributes('aria-expanded')).toBe('true')
    wrapper.unmount()
  })

  it('shows the selected values, indented, then the next ones', async () => {
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), {
      state: 'values',
      column: 'doc',
      kind: 'json',
      cells: [
        { row: 1, value: '{"a":1}' },
        { row: 2, value: null },
      ],
    })
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.data-explorer-message').exists()).toBe(false)
    expect(editorText(wrapper)).toBe('[\n    {\n        "a": 1\n    },\n    null\n]')
    expect(wrapper.text()).toContain('doc · JSON · 2 valeurs')
    explorer.show(1, Symbol('grid'), {
      state: 'values',
      column: 'doc',
      kind: 'xml',
      cells: [{ row: 3, value: '<a><b/></a>' }],
    })
    await wrapper.vm.$nextTick()
    expect(editorText(wrapper)).toBe('<a>\n    <b/>\n</a>')
    wrapper.unmount()
  })

  it('wraps long lines on demand, off by default, and remembers the choice', async () => {
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), {
      state: 'values',
      column: 'doc',
      kind: 'json',
      cells: [{ row: 1, value: '{"a":1}' }],
    })
    await wrapper.vm.$nextTick()
    const editor = wrapper.find('.cm-content')
    const button = wrapper.find('[aria-label="Retour à la ligne"]')
    expect(editor.classes()).not.toContain('cm-lineWrapping')
    expect(button.attributes('aria-pressed')).toBe('false')
    await button.trigger('click')
    expect(editor.classes()).toContain('cm-lineWrapping')
    expect(button.attributes('aria-pressed')).toBe('true')
    expect(useUserDisplayStore().display.explorer.wrap).toBe(true)
    wrapper.unmount()
  })

  it('searches as the expression is typed, highlights then filters the results', async () => {
    const { explorer, wrapper } = mountExplorer()
    explorer.show(1, Symbol('grid'), {
      state: 'values',
      column: 'doc',
      kind: 'json',
      cells: [{ row: 1, value: '{"a":[1,2,3]}' }],
    })
    await wrapper.vm.$nextTick()
    await wrapper.find('[aria-label="Rechercher"]').trigger('click')
    const field = wrapper.find('[aria-label="Expression de recherche"]')
    await field.setValue('$.a[?@ > 1]')
    const highlighted = () => wrapper.findAll('.cm-dataMatch, .cm-dataMatch-current')
    expect(highlighted().map((mark) => mark.text())).toEqual(['2', '3'])
    expect(wrapper.find('.cm-dataMatch-current').text()).toBe('2')
    expect(wrapper.find('.data-explorer-search-status').text()).toBe('1 / 2')
    await field.trigger('keydown', { key: 'Enter' })
    expect(wrapper.find('.cm-dataMatch-current').text()).toBe('3')
    expect(wrapper.find('.data-explorer-search-status').text()).toBe('2 / 2')

    await field.setValue('$.a[?')
    expect(wrapper.find('.data-explorer-search-error').text()).toMatch(
      /^Expression JSONPath invalide/,
    )
    expect(highlighted()).toHaveLength(2)

    await field.setValue('$.a[?@ > 1]')
    await wrapper.find('[aria-label="Filtrer"]').trigger('click')
    expect(editorText(wrapper)).toBe('[\n    2,\n    3\n]')
    expect(wrapper.find('.data-explorer-search-status').text()).toBe('1 / 2')
    expect(highlighted().map((mark) => mark.text())).toEqual(['2'])
    await field.trigger('keydown', { key: 'Enter' })
    expect(wrapper.find('.data-explorer-search-status').text()).toBe('2 / 2')
    expect(highlighted().map((mark) => mark.text())).toEqual(['3'])
    expect(cursor(wrapper)).toBe(editorText(wrapper).indexOf('3'))

    await wrapper.find('[aria-label="Rechercher"]').trigger('click')
    expect(editorText(wrapper)).toBe('{\n    "a": [\n        1,\n        2,\n        3\n    ]\n}')
    wrapper.unmount()
  })
})
