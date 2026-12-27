import { Download } from '@lucide/vue'
import { describe, expect, it } from 'vitest'

import { mount } from '@vue/test-utils'

import { NO_CHART, type QueryTab } from '@/api/querySession/state'
import type { RefreshState } from '@/api/querySession/selectors'

import ResultTabActions from '../ResultTabActions.vue'
import type { MenuGroup } from '@/components/ui/menuItem'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import { finishedTab } from './resultTabs'

/**
 * Mounts the buttons of a tab.
 *
 * @param tab Tab shown.
 * @param refresh Refresh state of the tab.
 * @param exportGroups Choices of the export menu.
 */
function mountActions(tab: QueryTab, refresh: RefreshState = 'idle', exportGroups?: MenuGroup[]) {
  return mount(ResultTabActions, { props: { tab, refresh, exportGroups } })
}

describe('ResultTabActions', () => {
  it('refreshes the tab, or stops its refresh', async () => {
    const tab = finishedTab(['id'], [['1']])
    const idle = mountActions(tab)
    await idle.find('[aria-label="Rafraîchir"]').trigger('click')
    expect(idle.emitted('refresh')).toHaveLength(1)

    const running = mountActions(tab, 'running')
    await running.find('[aria-label="Arrêter le rafraîchissement"]').trigger('click')
    expect(running.emitted('stop-refresh')).toHaveLength(1)

    const unavailable = mountActions(tab, 'unavailable')
    expect(unavailable.find('[aria-label="Rafraîchir"]').attributes('disabled')).toBeDefined()
  })

  it('keeps the refresh of a refused query, disabled, saying why', () => {
    const tab = { ...finishedTab(['id'], [['1']]), refreshRefusal: 'write' as const }
    const button = mountActions(tab, 'refused').find('[aria-label="Rafraîchir"]')
    expect(button.attributes('disabled')).toBeDefined()
    expect(button.attributes('data-tooltip')).toBe('Rafraîchissement indisponible')
    expect(button.attributes('data-tooltip-description')).toBe(
      'Cette requête modifie la base : réexécutez-la depuis l’éditeur',
    )
  })

  it('refreshes a tab without a grid, which has no filter button', () => {
    const wrapper = mountActions(finishedTab([]))
    expect(wrapper.find('[aria-label="Rafraîchir"]').exists()).toBe(true)
    expect(wrapper.find('[aria-pressed]').exists()).toBe(false)
  })

  it('expands the filter, and shows it pressed, then active', async () => {
    const tab = finishedTab(['id'], [['1']])
    const wrapper = mountActions(tab)
    const button = () => wrapper.find('[aria-pressed]')
    expect(button().attributes('aria-label')).toBe('Filtrer')
    await button().trigger('click')
    expect(wrapper.emitted('toggle-filter')).toHaveLength(1)

    await wrapper.setProps({ tab: { ...tab, filterOpen: true } })
    expect(button().attributes('aria-pressed')).toBe('true')
    expect(button().attributes('aria-label')).toBe('Masquer le filtre')

    await wrapper.setProps({ tab: { ...tab, filter: { text: 'a', column: null } } })
    expect(button().attributes('aria-label')).toBe('Filtrer (filtre actif)')
  })

  it('offers the export menu of a tab that shows a grid', () => {
    const groups: MenuGroup[] = [
      { label: 'Fichier', items: [{ label: 'Résultat affiché en CSV (1 ligne)', icon: Download }] },
    ]
    const grid = mountActions(finishedTab(['id'], [['1']]), 'idle', groups)
    expect(grid.findComponent(UiDropdownMenu).props('groups')).toEqual(groups)
    expect(grid.find('[aria-label="Exporter"]').exists()).toBe(true)

    const empty = mountActions(finishedTab([]), 'idle', groups)
    expect(empty.findComponent(UiDropdownMenu).exists()).toBe(false)
  })

  it('switches between the table and the chart, and opens the settings of the chart', async () => {
    const tab = finishedTab(['id'], [['1']])
    const mountCharts = (shown: QueryTab) =>
      mount(ResultTabActions, { props: { tab: shown, refresh: 'idle', chart: shown.chart } })
    const table = mountCharts(tab)
    expect(table.find('[aria-label="Réglages du graphique"]').exists()).toBe(false)
    await table.find('[aria-label="Graphique"]').trigger('click')
    expect(table.emitted('chart')).toEqual([[{ ...tab.chart, shown: true }]])

    const chart = mountCharts({ ...tab, chart: { ...tab.chart, shown: true } })
    await chart.find('[aria-label="Réglages du graphique"]').trigger('click')
    expect(chart.emitted('chart')).toEqual([[{ ...tab.chart, shown: true, settings_open: false }]])
  })

  it('offers no chart where the parent has no place for it, nor without a grid', () => {
    expect(
      mountActions(finishedTab(['id'], [['1']]))
        .find('[role=radiogroup]')
        .exists(),
    ).toBe(false)
    const wrapper = mount(ResultTabActions, {
      props: { tab: finishedTab([]), refresh: 'idle', chart: NO_CHART },
    })
    expect(wrapper.find('[aria-label="Graphique"]').exists()).toBe(false)
  })
})
