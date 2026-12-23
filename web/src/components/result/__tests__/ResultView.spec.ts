import { createPinia, setActivePinia } from 'pinia'
import { MYSQL_CAPABILITIES } from '@/api/__tests__/capabilities'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { plain } from '@/api/messages'
import { nextTick } from 'vue'

import { flushPromises, mount } from '@vue/test-utils'

import type { ExportInfo } from '@/api/generated/ExportInfo'
import type { ExportRequest } from '@/api/generated/ExportRequest'
import type { SourceInfo } from '@/api/generated/SourceInfo'
import { type QueryTab } from '@/api/querySession/state'
import { formatInstant } from '@/utils/format'

import ResultView from '../ResultView.vue'
import ResultFilter from '../ResultFilter.vue'
import UiStatusBar from '@/components/ui/UiStatusBar.vue'
import { finishedTab } from './resultTabs'

const startExport = vi.fn<(requested: ExportRequest) => Promise<ExportInfo>>()

vi.mock('@/api/exports', () => ({
  startExport: (requested: ExportRequest) => startExport(requested),
  listExports: async () => ({
    exports: [],
    orphans: { count: 0, bytes: 0 },
  }),
}))

vi.mock('@/api/dialectSyntax', () => ({
  // The lexical rules that the CTE of another dialect follows: those of
  // MySQL and MariaDB, or of SQLite.
  fetchDialectSyntax: async (flavor: string) => {
    const mysql = flavor !== 'sqlite'
    return {
      reserved: ['SELECT'],
      keywords: [],
      types: [],
      literals: [],
      lexical: { double_quoted_strings: mysql, backslash_escapes: mysql },
    }
  },
}))

beforeEach(() => {
  setActivePinia(createPinia())
  startExport.mockReset()
})

/**
 * MariaDB server of the editor, in its default modes.
 */
const MARIADB: SourceInfo = {
  flavor: 'mariadb',
  version: '11.4.13-MariaDB',
  ansi_quotes: false,
  no_backslash_escapes: false,
  oldest_supported: null,
  capabilities: MYSQL_CAPABILITIES,
}

/**
 * Mounts the content of a tab, with its filter, on connection 7 and
 * database `shop`, indented by 4 spaces.
 *
 * @param tab Tab of the query.
 * @param server Server of the editor.
 */
function mountTab(tab: QueryTab, server: SourceInfo | null = MARIADB) {
  return mount(ResultView, {
    props: {
      tab,
      displayed: false,
      filter: tab.filter,
      connectionId: 7,
      editorId: 2,
      namespace: ['shop'],
      server,
      indentSize: 4,
    },
  })
}

/**
 * Choice of the export menu of a mounted tab, by the heading of its group and
 * the start of its label.
 *
 * @param wrapper Mounted tab.
 * @param group Heading of the group.
 * @param start Start of the label.
 */
function menuItem(wrapper: ReturnType<typeof mountTab>, group: string, start: string) {
  return wrapper.vm.exportGroups
    .find((candidate) => candidate.label === group)
    ?.items.find((item) => item.label.startsWith(start))
}

/**
 * Runs the full export offered by the export menu of a mounted tab.
 *
 * @param wrapper Mounted tab.
 */
async function exportFull(wrapper: ReturnType<typeof mountTab>): Promise<void> {
  await nextTick()
  menuItem(wrapper, 'Fichier', 'Résultat complet')?.onSelect?.()
  await flushPromises()
}

/**
 * Tab of a result with two columns `id` and `name`, three rows.
 */
function threeRows(): QueryTab {
  return finishedTab(
    ['id', 'name'],
    [
      ['1', 'a'],
      ['2', 'b'],
      ['3', 'c'],
    ],
  )
}

describe('ResultView', () => {
  it('shows the status of the result in its bar, one item each', async () => {
    const tab = finishedTab(['id'], [['1'], ['2']])
    const wrapper = mountTab(tab)
    const items = () =>
      wrapper
        .findComponent(UiStatusBar)
        .findAll('span')
        .map((item) => item.text())
    const instant = formatInstant(1_792_500_000_000)
    expect(items()).toEqual([
      '2 lignes',
      'exécution 2 ms',
      'transfert 3 ms',
      '120 o',
      '40,0 ko/s',
      instant,
    ])

    await wrapper.setProps({ filter: { text: '2', column: null } })
    expect(items()[0]).toBe('1 / 2 lignes')
  })

  it('shows the durations alone without a grid', () => {
    const wrapper = mountTab(finishedTab([]))
    const items = wrapper.findComponent(UiStatusBar).findAll('span')
    expect(items.map((item) => item.text())).toEqual(['exécution 3 ms'])
  })

  it('says the query runs in the room of the grid, above the status bar', () => {
    const tab = { ...finishedTab([]), done: false, result: null, startedAt: performance.now() }
    const wrapper = mountTab(tab)
    const status = wrapper.find('[role=status]')
    expect(status.text()).toBe('Calcul en cours…')
    expect(status.element.nextElementSibling).toBe(wrapper.findComponent(UiStatusBar).element)
  })

  it('keeps the rows of a query stopped during the reception, marked as cut', () => {
    const tab = {
      ...finishedTab(['id'], [['1'], ['2']]),
      error: plain('Requête interrompue par l’utilisateur.'),
      interrupted: true,
    }
    const wrapper = mountTab(tab)
    expect(wrapper.find('[role=alert]').exists()).toBe(false)
    expect(wrapper.find('.grid-scroller').exists()).toBe(true)
    const badge = wrapper.findComponent(UiStatusBar).findAll('span')[0]!
    expect(badge.text()).toBe('Résultat tronqué')
  })

  it('says a query stopped before its columns was stopped, without an error', () => {
    const tab = {
      ...finishedTab([]),
      error: plain('Requête interrompue par l’utilisateur.'),
      interrupted: true,
    }
    const wrapper = mountTab(tab)
    expect(wrapper.text()).toContain('Requête arrêtée.')
    expect(wrapper.text()).not.toContain('interrompue')
    expect(wrapper.text()).not.toContain('Résultat tronqué')
  })

  it('no longer says the query runs once it has ended', () => {
    const wrapper = mountTab(finishedTab([]))
    expect(wrapper.find('[role=status]').text()).toBe('')
  })

  it('shows the form of the filter while it is expanded, and the grid under it', async () => {
    const tab = finishedTab(['id'], [['1']])
    const wrapper = mountTab(tab)
    expect(wrapper.findComponent(ResultFilter).exists()).toBe(false)

    await wrapper.setProps({ tab: { ...tab, filterOpen: true } })
    const filter = wrapper.findComponent(ResultFilter).element
    expect(filter.nextElementSibling).toBe(wrapper.find('.grid-scroller').element)
  })

  it('offers to download the displayed result, or the selection when there is one', async () => {
    const wrapper = mountTab(
      finishedTab(
        ['id', 'name'],
        [
          ['1', 'a'],
          ['2', 'b'],
          ['3', 'c'],
        ],
      ),
    )
    const label = () => wrapper.vm.exportGroups[0]?.items[0]?.label
    // The grid counts its rows once mounted: the menu follows on the next render.
    await nextTick()
    expect(label()).toBe('Résultat affiché en CSV (3 lignes)')

    await wrapper.find('.grid-corner').trigger('mousedown')
    expect(label()).toBe('Sélection en CSV (3 lignes × 2 colonnes)')
  })

  it('exports the full result, with its total when the displayed result is complete', async () => {
    startExport.mockRejectedValue(new Error('Serveur Prisme injoignable.'))
    await exportFull(mountTab(threeRows()))
    expect(startExport).toHaveBeenCalledWith({
      connection_id: 7,
      namespace: ['shop'],
      sql: 'SELECT 1',
      columns: [0, 1],
      name: expect.stringMatching(/^Résultat No 1 \d{8}-\d{6}\.csv$/),
      expected_rows: 3,
      editor_id: 2,
    })

    const truncated = threeRows()
    truncated.result = { ...truncated.result!, truncated: true }
    await exportFull(mountTab(truncated))
    expect(startExport.mock.calls[1]?.[0].expected_rows).toBeUndefined()
  })

  it('refuses the full export of columns of the same name', async () => {
    await exportFull(mountTab(finishedTab(['id', 'id'], [['1', '2']])))
    expect(startExport).not.toHaveBeenCalled()
  })

  it('groups the choices by destination, the CTE per dialect, that of the server first', async () => {
    const wrapper = mountTab(threeRows())
    await nextTick()
    expect(
      wrapper.vm.exportGroups.map((group) => [group.label, group.items.map((item) => item.label)]),
    ).toEqual([
      [
        'Fichier',
        [
          'Résultat affiché en CSV (3 lignes)',
          'Résultat affiché en CTE (.sql)',
          'Résultat complet en CSV (requête relancée)',
        ],
      ],
      ['Presse-papiers', ['Résultat affiché en CTE', 'Sélection en clause IN']],
      ['Éditeur', ['Résultat affiché en CTE', 'Sélection en clause IN']],
    ])
    const file = menuItem(wrapper, 'Fichier', 'Résultat affiché en CTE')
    expect(file?.disabled).toBe(false)
    expect(file?.items?.map((item) => item.label)).toEqual([
      'MariaDB',
      'MySQL',
      'PostgreSQL',
      'ClickHouse',
      'SQLite',
      'DuckDB',
    ])

    await wrapper.find('.grid-corner').trigger('mousedown')
    expect(menuItem(wrapper, 'Presse-papiers', 'Sélection')?.label).toBe('Sélection en CTE')
  })

  it('copies the CTE of the chosen dialect to the clipboard', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue()
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const wrapper = mountTab(threeRows())
    await nextTick()
    menuItem(wrapper, 'Presse-papiers', 'Résultat affiché')?.items?.[1]?.onSelect?.()
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith(
      [
        'WITH ds (id, name) AS (',
        '    VALUES',
        "        ROW ('1', 'a'),",
        "        ROW ('2', 'b'),",
        "        ROW ('3', 'c')",
        ')',
        'SELECT ALL id, name',
        'FROM ds',
        ';',
        '',
      ].join('\n'),
    )
    vi.unstubAllGlobals()
  })

  it('hands the CTE of the dialect of its server to the editor', async () => {
    const wrapper = mountTab(threeRows())
    await nextTick()
    menuItem(wrapper, 'Éditeur', 'Résultat affiché')?.onSelect?.()
    await flushPromises()
    expect(wrapper.emitted('insert-cte')?.[0]?.[0]).toBe(
      [
        'WITH ds (id, name) AS (',
        '    VALUES',
        "        ('1', 'a'),",
        "        ('2', 'b'),",
        "        ('3', 'c')",
        ')',
        'SELECT ALL id, name',
        'FROM ds',
      ].join('\n'),
    )
  })

  it('offers the IN clause for a selection whose rows share their columns', async () => {
    const wrapper = mountTab(threeRows())
    await nextTick()
    const item = () => menuItem(wrapper, 'Presse-papiers', 'Sélection en clause IN')
    expect(item()?.disabled).toBe(true)
    expect(item()?.hint).toEqual({ title: 'Sélectionnez une ou plusieurs colonnes' })

    // Cell (1, id), then Ctrl+click on cell (2, name): a diagonal.
    const cell = (row: number, column: number) =>
      wrapper.findAll('.grid-row:not(.grid-header)')[row]!.findAll('.grid-cell')[column]!
    await cell(0, 0).trigger('mousedown')
    await cell(1, 1).trigger('mousedown', { ctrlKey: true })
    expect(item()?.disabled).toBe(true)
    expect(item()?.hint).toMatchObject({ title: 'Sélection malformée' })
    expect(menuItem(wrapper, 'Éditeur', 'Sélection en clause IN')?.disabled).toBe(true)

    await cell(1, 0).trigger('mousedown', { ctrlKey: true })
    await cell(0, 1).trigger('mousedown', { ctrlKey: true })
    expect(item()?.disabled).toBe(false)
  })

  it('copies the selection as an IN clause, or hands it to the editor', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue()
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const wrapper = mountTab(threeRows())
    await nextTick()
    const cell = (row: number, column: number) =>
      wrapper.findAll('.grid-row:not(.grid-header)')[row]!.findAll('.grid-cell')[column]!
    await cell(0, 1).trigger('mousedown')
    await cell(2, 1).trigger('mousedown', { shiftKey: true })
    menuItem(wrapper, 'Presse-papiers', 'Sélection en clause IN')?.onSelect?.()
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith("IN ('a', 'b', 'c')")
    vi.unstubAllGlobals()

    await wrapper.find('.grid-corner').trigger('mousedown')
    menuItem(wrapper, 'Éditeur', 'Sélection en clause IN')?.onSelect?.()
    await flushPromises()
    expect(wrapper.emitted('insert-in')?.[0]?.[0]).toBe(
      ['IN (', "    ('1', 'a'),", "    ('2', 'b'),", "    ('3', 'c')", ')'].join('\n'),
    )
  })

  it('refuses the CTE of columns of the same name', async () => {
    const wrapper = mountTab(finishedTab(['id', 'id'], [['1', '2']]))
    await nextTick()
    menuItem(wrapper, 'Éditeur', 'Résultat affiché')?.onSelect?.()
    await flushPromises()
    expect(wrapper.emitted('insert-cte')).toBeUndefined()
  })

  it('waits for the session and for a row, and for MySQL 8.0.19 to insert', async () => {
    const without = mountTab(threeRows(), null)
    await nextTick()
    expect(menuItem(without, 'Fichier', 'Résultat affiché en CTE')?.disabled).toBe(true)

    const empty = mountTab(finishedTab(['id'], []))
    await nextTick()
    expect(menuItem(empty, 'Presse-papiers', 'Résultat affiché')?.disabled).toBe(true)

    const old = mountTab(threeRows(), { ...MARIADB, flavor: 'mysql', version: '8.0.18' })
    await nextTick()
    const insert = menuItem(old, 'Éditeur', 'Résultat affiché')
    expect(insert?.disabled).toBe(true)
    expect(insert?.hint).toMatchObject({ title: 'Indisponible avec MySQL 8.0.18' })
    expect(menuItem(old, 'Fichier', 'Résultat affiché en CTE')?.disabled).toBe(false)
  })

  it('makes a targeted filter global for new columns, and keeps it for the same ones', async () => {
    const tab = { ...finishedTab(['id'], [['1']]), filter: { text: 'a', column: 0 } }
    const wrapper = mountTab(tab)

    await wrapper.setProps({ tab: { ...tab, result: finishedTab(['id'], [['2']]).result } })
    expect(wrapper.emitted('update:filter')).toBeUndefined()

    await wrapper.setProps({ tab: { ...tab, result: finishedTab(['name'], [['2']]).result } })
    expect(wrapper.emitted('update:filter')).toEqual([[{ text: 'a', column: null }]])
  })
})
