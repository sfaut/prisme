import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { enableAutoUnmount, mount } from '@vue/test-utils'
import { nextTick, ref } from 'vue'

import type { ColumnTypeInfo } from '@/api/generated/ColumnTypeInfo'
import { type GridLayout, NO_FILTER, type UserFilter } from '@/api/querySession/state'
import { DOCUMENT_EXPLORER } from '@/components/explorer/documentExplorer'
import { useExplorerStore } from '@/stores/explorer'

import ResultGrid from '../ResultGrid.vue'

beforeEach(() => setActivePinia(createPinia()))

// A grid left mounted would go on publishing to the store of its own test.
enableAutoUnmount(afterEach)

/**
 * Mounts the grid.
 *
 * @param columns Names of the columns.
 * @param rows Rows of the result.
 * @param layout Saved layout, none by default.
 * @param columnTypes Types of the columns, none by default.
 * @param filter User filter, none by default.
 */
function mountGrid(
  columns: string[],
  rows: (string | null)[][],
  layout: GridLayout | null = null,
  columnTypes: ColumnTypeInfo[] = [],
  filter: UserFilter = NO_FILTER,
) {
  const rightAligned = columns.map(() => false)
  return mount(ResultGrid, {
    props: {
      columns,
      rightAligned,
      columnTypes,
      rows,
      rowCount: rows.length,
      layout,
      filter,
    },
  })
}

describe('ResultGrid', () => {
  it('shows the type of each column with an icon, its name and type on hover', () => {
    const wrapper = mountGrid(['id', 'name'], [['1', 'a']], null, [
      { family: 'integer', name: 'INT UNSIGNED' },
      { family: 'text', name: 'VARCHAR(20)' },
    ])
    // Integer: the "123" mark; text: the "Aa" icon.
    expect(wrapper.find('.grid-type-glyph').text()).toBe('123')
    expect(wrapper.findAll('.grid-type-icon')).toHaveLength(1)
    expect(wrapper.find('.grid-column-type').exists()).toBe(false)
    const names = wrapper.findAll('.grid-column-name')
    expect(names[1]?.attributes('data-tooltip')).toBe('name')
    expect(names[1]?.attributes('data-tooltip-description')).toContain('VARCHAR(20)')
  })

  it('selects everything with a click on the top left corner', async () => {
    const wrapper = mountGrid(['id', 'name'], [['1', 'a']])
    await wrapper.find('.grid-corner').trigger('mousedown')
    const headers = wrapper.findAll('.grid-column-header')
    expect(headers.map((header) => header.classes('selected'))).toEqual([true, true])
  })

  it('inverts the selection with Alt+click on the top left corner', async () => {
    HTMLElement.prototype.setPointerCapture = () => {}
    const wrapper = mountGrid(['id', 'name', 'city'], [['1', 'a', 'b']])
    const selected = () =>
      wrapper.findAll('.grid-column-header').map((header) => header.classes('selected'))
    const corner = wrapper.find('.grid-corner')
    // Nothing selected: everything.
    await corner.trigger('mousedown', { altKey: true })
    expect(selected()).toEqual([true, true, true])
    // Everything selected: nothing.
    await corner.trigger('mousedown', { altKey: true })
    expect(selected()).toEqual([false, false, false])
    // One column selected: the two others.
    await wrapper.findAll('.grid-column-name')[1]!.trigger('pointerdown')
    expect(selected()).toEqual([false, true, false])
    await corner.trigger('mousedown', { altKey: true })
    expect(selected()).toEqual([true, false, true])
    // Without Alt, the corner selects everything.
    await corner.trigger('mousedown')
    expect(selected()).toEqual([true, true, true])
  })

  it('unselects a selected column with Ctrl, toggles columns with Alt', async () => {
    HTMLElement.prototype.setPointerCapture = () => {}
    const wrapper = mountGrid(['id', 'name', 'city'], [['1', 'a', 'b']])
    const selected = () =>
      wrapper.findAll('.grid-column-header').map((header) => header.classes('selected'))
    const names = wrapper.findAll('.grid-column-name')
    // jsdom has no PointerEvent: a mouse event of that name, keys set at its creation.
    const press = async (column: number, key: 'ctrlKey' | 'altKey') => {
      names[column]!.element.dispatchEvent(
        new MouseEvent('pointerdown', { bubbles: true, cancelable: true, [key]: true }),
      )
      await nextTick()
    }
    await wrapper.find('.grid-corner').trigger('mousedown')
    await press(1, 'ctrlKey')
    expect(selected()).toEqual([true, false, true])
    // Ctrl on an unselected column adds it back.
    await press(1, 'ctrlKey')
    expect(selected()).toEqual([true, true, true])
    await press(0, 'altKey')
    expect(selected()).toEqual([false, true, true])
    await press(0, 'altKey')
    expect(selected()).toEqual([true, true, true])
  })

  it('fits a column to its content, then gives back its estimated width', async () => {
    const wrapper = mountGrid(['texte'], [['x'.repeat(100)]])
    // The width of the only column: the template after the row numbers.
    const width = () =>
      (wrapper.find('.grid-header').element as HTMLElement).style.gridTemplateColumns.replace(
        /^max-content /,
        '',
      )
    const estimated = 'var(--grid-estimated-max-width)'
    const fitted = 'var(--grid-fitted-max-width)'
    expect(width()).toContain(estimated)
    await wrapper.find('.grid-resizer').trigger('dblclick')
    expect(width()).toContain(fitted)
    await wrapper.find('.grid-resizer').trigger('dblclick')
    expect(width()).toContain(estimated)
  })

  it('shows the headers', () => {
    const wrapper = mountGrid(
      ['id', 'name'],
      [
        ['1', 'a'],
        ['2', null],
      ],
    )
    const headers = wrapper.findAll('.grid-column-name').map((header) => header.text())
    expect(headers).toEqual(['id', 'name'])
  })

  it('marks the line breaks of a value, and shows NULL apart', () => {
    const wrapper = mountGrid(['text'], [['a\r\nb\nc\rd'], [null], ['plain']])
    const cells = wrapper.findAll('.grid-cell')
    expect(cells[0]!.text()).toBe('a↵b↵c↵d')
    expect(cells[0]!.findAll('.line-break')).toHaveLength(3)
    expect(cells[1]!.text()).toBe('NULL')
    expect(cells[1]!.find('.line-break').exists()).toBe(false)
    expect(cells[2]!.find('.line-break').exists()).toBe(false)
  })

  it('shows the rows that its filter keeps, in all the columns or in one', async () => {
    const wrapper = mountGrid(
      ['id', 'name'],
      [
        ['1', 'a'],
        ['2', null],
      ],
    )
    expect(wrapper.vm.keptCount).toBe(2)
    await wrapper.setProps({ filter: { text: 'null', column: null } })
    expect(wrapper.vm.keptCount).toBe(1)
    await wrapper.setProps({ filter: { text: '1', column: 1 } })
    expect(wrapper.vm.keptCount).toBe(0)
    await wrapper.setProps({ filter: { text: '1', column: 0 } })
    expect(wrapper.vm.keptCount).toBe(1)
  })
})

describe('ResultGrid during a reception', () => {
  it('follows the rows received into the same array', async () => {
    const rows = [['1'], ['2']]
    const wrapper = mountGrid(['id'], rows)
    rows.push(['3'])
    await wrapper.setProps({ rowCount: rows.length })
    // The view grows in place: the grid must still see its new length.
    expect(wrapper.vm.keptCount).toBe(3)
    expect(wrapper.find('.grid-body').attributes('style')).toContain(
      'calc(var(--grid-row-height) * 3)',
    )
  })
})

describe('ResultGrid after a new result', () => {
  it('keeps the sort when the same columns come back, after a reconnection', async () => {
    const wrapper = mountGrid(['id'], [['2'], ['1']])
    await wrapper.find('.grid-sort').trigger('click')
    expect(wrapper.find('.grid-sort').text()).toBe('▲')
    await wrapper.setProps({ columns: ['id'], rows: [['2'], ['1']], rowCount: 2 })
    expect(wrapper.find('.grid-sort').text()).toBe('▲')
  })

  it('opens with the layout saved on its columns', () => {
    const wrapper = mountGrid(['id', 'name'], [['1', 'a']], {
      columns: ['id', 'name'],
      widths: [null, null],
      order: [1, 0],
      sort: { column: 0, direction: 'desc' },
      scroll_top: 0,
      scroll_left: 0,
    })
    const names = wrapper.findAll('.grid-header .grid-column-label').map((name) => name.text())
    expect(names).toEqual(['name', 'id'])
    expect(wrapper.findAll('.grid-sort')[1]!.text()).toBe('▼')
  })

  it('gives its new layout to the tab', async () => {
    const wrapper = mountGrid(['id'], [['2'], ['1']])
    await wrapper.find('.grid-sort').trigger('click')
    const emitted = wrapper.emitted('update:layout') ?? []
    expect(emitted[emitted.length - 1]).toEqual([
      {
        columns: ['id'],
        widths: [null],
        order: [0],
        sort: { column: 0, direction: 'asc' },
        scroll_top: 0,
        scroll_left: 0,
      },
    ])
  })

  it('drops the sort when the columns change', async () => {
    const wrapper = mountGrid(['id'], [['2'], ['1']])
    await wrapper.find('.grid-sort').trigger('click')
    await wrapper.setProps({ columns: ['other'], rows: [['2'], ['1']], rowCount: 2 })
    expect(wrapper.find('.grid-sort').text()).toBe('⇅')
  })
})

describe('ResultGrid with a large result', () => {
  const rows = Array.from({ length: 5000 }, (_, index) => [`row ${index}`])

  /**
   * Number of rows of the view: the height of the list, at the theme's row height.
   *
   * @param wrapper Mounted grid.
   */
  function viewLength(wrapper: ReturnType<typeof mountGrid>): number {
    const style = wrapper.find('.grid-body').attributes('style') ?? ''
    return Number(/var\(--grid-row-height\) \* (\d+)/.exec(style)?.[1])
  }

  it('takes every row at once without a filter nor a sort', () => {
    expect(viewLength(mountGrid(['id'], rows))).toBe(5000)
  })

  it('computes a filtered view a chunk per frame, up to every kept row', async () => {
    const wrapper = mountGrid(['id'], rows, null, [], { text: 'row', column: null })
    expect(viewLength(wrapper)).toBe(2000)
    await vi.waitFor(() => expect(viewLength(wrapper)).toBe(5000), { timeout: 5000 })
  })
})

describe('ResultGrid and the data explorer', () => {
  // jsdom has no pointer capture, used by a press on a column name.
  beforeEach(() => {
    HTMLElement.prototype.setPointerCapture = () => {}
  })

  /**
   * Is the explorer of the document open? The document gives it to its grid.
   */
  const explorerOpen = ref(false)
  const global = {
    provide: { [DOCUMENT_EXPLORER as symbol]: { documentId: 0, open: () => explorerOpen.value } },
  }
  beforeEach(() => {
    explorerOpen.value = false
  })

  const columns = ['id', 'doc']
  const rows = [
    ['1', '{"a":1}'],
    ['2', '{"b":2}'],
  ]
  const columnTypes: ColumnTypeInfo[] = [
    { family: 'integer', name: 'INT' },
    { family: 'text', name: 'LONGTEXT' },
  ]

  it('opens the explorer, and gives it the selected values of a JSON column', async () => {
    const explorer = useExplorerStore()
    const wrapper = mount(ResultGrid, {
      global,
      props: {
        columns,
        rightAligned: [true, false],
        columnTypes,
        rows,
        rowCount: 2,
        displayed: true,
        filter: NO_FILTER,
      },
    })
    explorerOpen.value = true
    await nextTick()
    expect(explorer.contentOf(0)).toEqual({ state: 'none' })
    await wrapper.findAll('.grid-column-name')[1]!.trigger('pointerdown')
    expect(explorer.contentOf(0)).toEqual({
      state: 'values',
      column: 'doc',
      kind: 'json',
      cells: [
        { row: 1, value: '{"a":1}' },
        { row: 2, value: '{"b":2}' },
      ],
    })
    // Every column: the rows, as text.
    await wrapper.find('.grid-corner').trigger('mousedown')
    expect(explorer.contentOf(0)).toMatchObject({ state: 'records', columns: 2 })
    // Off screen (another tab, another editor): the explorer no longer shows it.
    await wrapper.setProps({ displayed: false })
    expect(explorer.contentOf(0)).toEqual({ state: 'none' })
  })

  it('takes a column of type JSON as JSON, scalars included', async () => {
    const explorer = useExplorerStore()
    explorerOpen.value = true
    const wrapper = mount(ResultGrid, {
      global,
      props: {
        columns: ['value'],
        rightAligned: [false],
        columnTypes: [{ family: 'json', name: 'JSON' }],
        rows: [['1.50']],
        rowCount: 1,
        displayed: true,
        filter: NO_FILTER,
      },
    })
    // Without layout, jsdom draws no row: the column is selected by its name.
    await wrapper.find('.grid-column-name').trigger('pointerdown')
    expect(explorer.contentOf(0)).toEqual({
      state: 'values',
      column: 'value',
      kind: 'json',
      cells: [{ row: 1, value: '1.50' }],
    })
  })

  it('gives nothing while it is off screen', async () => {
    const explorer = useExplorerStore()
    explorerOpen.value = true
    const wrapper = mount(ResultGrid, {
      global,
      props: {
        columns,
        rightAligned: [true, false],
        columnTypes,
        rows,
        rowCount: 2,
        filter: NO_FILTER,
      },
    })
    await wrapper.findAll('.grid-column-name')[0]!.trigger('pointerdown')
    expect(explorer.contentOf(0)).toEqual({ state: 'none' })
  })
})
