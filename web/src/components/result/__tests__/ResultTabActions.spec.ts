import { Download } from '@lucide/vue'
import { describe, expect, it } from 'vitest'

import { mount } from '@vue/test-utils'

import type { QueryTab } from '@/api/querySession/state'

import ResultTabActions from '../ResultTabActions.vue'
import type { MenuGroup } from '@/components/ui/menuItem'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import { finishedTab } from './resultTabs'

/**
 * Mounts the buttons of a tab.
 *
 * @param tab Tab shown.
 * @param exportGroups Choices of the export menu.
 */
function mountActions(tab: QueryTab, exportGroups?: MenuGroup[]) {
  return mount(ResultTabActions, { props: { tab, exportGroups } })
}

describe('ResultTabActions', () => {
  it('has no button for a tab without a grid', () => {
    expect(mountActions(finishedTab([])).find('button').exists()).toBe(false)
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
    const grid = mountActions(finishedTab(['id'], [['1']]), groups)
    expect(grid.findComponent(UiDropdownMenu).props('groups')).toEqual(groups)
    expect(grid.find('[aria-label="Exporter"]').exists()).toBe(true)

    const empty = mountActions(finishedTab([]), groups)
    expect(empty.findComponent(UiDropdownMenu).exists()).toBe(false)
  })
})
