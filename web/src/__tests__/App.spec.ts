import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { mount } from '@vue/test-utils'
import type { Settings } from '@/api/generated/Settings'
import App from '../App.vue'
import { useSettingsStore } from '../stores/settings'
import { useUserDisplayStore } from '../stores/userDisplay'

vi.mock('@/api/connections', () => ({
  listConnections: async () => [],
}))

vi.mock('@/api/version', () => ({
  getVersion: async () => ({ version: '1.2.3' }),
}))

vi.mock('@/api/profile', () => ({
  getProfile: async () => ({ email: 'ada@example.com', first_name: 'Ada', last_name: 'Lovelace' }),
}))

// Empty history, without events.
vi.mock('@/api/console', () => ({
  listHistory: async () => [],
  listDebug: async () => [],
  clearHistory: async () => {},
  clearDebug: async () => {},
  logNotification: () => {},
  followConsole: () => () => {},
}))

// No export, without events.
vi.mock('@/api/exports', () => ({
  listExports: async () => ({
    exports: [],
    orphans: { count: 0, bytes: 0 },
  }),
  followExports: () => () => {},
}))

/**
 * Id of the next editor created.
 */
const editorIds = vi.hoisted(() => ({ next: 1 }))

/**
 * Saves of the displays of the editors.
 */
const saveEditorDisplay = vi.hoisted(() =>
  vi.fn<(typeof import('@/api/editors'))['saveEditorDisplay']>(async () => {}),
)

// No open document: the interface creates an editor, without a connection.
vi.mock('@/api/documents', () => ({ listDocuments: async () => [] }))
vi.mock('@/api/editors', () => ({
  createEditor: async () => ({
    id: editorIds.next++,
    name: '',
    connection_id: null,
    sql: '',
    display: null,
  }),
  saveEditorDisplay,
}))

beforeEach(() => {
  editorIds.next = 1
  saveEditorDisplay.mockClear()
  setActivePinia(createPinia())
  // The shortest delay of the settings: the displays of the editors, saved
  // with the delay of their text, come within the wait of `vi.waitFor`.
  useSettingsStore().settings = { editor_save_ms: 100 } as Settings
  // The navigator's tree (virtual scrolling) queries the media queries, missing
  // from jsdom. Without layout, it shows no node anyway.
  vi.stubGlobal('matchMedia', () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('App', () => {
  it('shows the logo of the application and invites to choose a source', async () => {
    const wrapper = mount(App)
    expect(wrapper.find('header h1 svg').attributes('aria-label')).toBe('Prisme')
    await vi.waitFor(() =>
      expect(wrapper.text()).toContain(
        'Faites Ctrl+clic (Cmd+clic sous macOS) sur une source de données',
      ),
    )
  })

  it('shows the version of the server next to the logo', async () => {
    const wrapper = mount(App)
    await vi.waitFor(() => expect(wrapper.find('header h1 + span').text()).toBe('v1.2.3'))
  })

  it('puts the editors’ tabs above the side panels, and the editor’s console under them', async () => {
    const wrapper = mount(App)
    const frame = wrapper.find('main')
    await vi.waitFor(() => expect(frame.find('[id^="navigator-panel-"]').exists()).toBe(true))
    const tabs = frame.find('[aria-label="Documents"]').element
    const navigator = frame.find('[id^="navigator-panel-"]').element
    expect(tabs.compareDocumentPosition(navigator) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(frame.find('[id^="explorer-panel-"]').exists()).toBe(true)
    const consolePanel = frame.find('[id^="console-panel-"]').element
    expect(
      navigator.compareDocumentPosition(consolePanel) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()
    wrapper.unmount()
  })

  it('opens and closes the side panels from the activity bar', async () => {
    window.localStorage.clear()
    const wrapper = mount(App)
    const objects = () => wrapper.find('aside').element.style.display !== 'none'
    const button = (label: string) => wrapper.find(`nav button[aria-label="${label}"]`)
    await vi.waitFor(() => expect(wrapper.find('aside').exists()).toBe(true))
    expect(objects()).toBe(true)
    expect(button('Navigateur d’objets').attributes('aria-pressed')).toBe('true')
    expect(button('Navigateur d’objets').attributes('data-tooltip')).toBe('Navigateur d’objets')
    expect(button('Navigateur d’objets').attributes('data-tooltip-shortcut')).toBe('Ctrl-K puis N')
    // The data explorer is closed by default: no trace of it but its button.
    expect(button('Explorateur de données').attributes('aria-pressed')).toBe('false')
    expect(wrapper.find('[aria-controls^="explorer-panel-"]').exists()).toBe(false)

    await button('Navigateur d’objets').trigger('click')
    expect(objects()).toBe(false)
    expect(wrapper.find('[aria-controls^="navigator-panel-"]').exists()).toBe(false)
    await vi.waitFor(() =>
      expect(saveEditorDisplay).toHaveBeenLastCalledWith(
        1,
        expect.objectContaining({
          panels: expect.objectContaining({ navigator: { open: false, size: null } }),
        }),
        expect.anything(),
      ),
    )
    await button('Navigateur d’objets').trigger('click')
    expect(objects()).toBe(true)

    await button('Explorateur de données').trigger('click')
    // Its file loads with its first opening.
    await vi.waitFor(
      () =>
        expect(wrapper.findAll('aside h2').map((title) => title.text())).toContain(
          'Explorateur de données',
        ),
      { timeout: 20_000 },
    )
    wrapper.unmount()
  })

  it('shows the filters of the console on request, in both tabs', async () => {
    window.localStorage.clear()
    const wrapper = mount(App)
    await vi.waitFor(() =>
      expect(wrapper.find('nav button[aria-label="Console"]').exists()).toBe(true),
    )
    await wrapper.find('nav button[aria-label="Console"]').trigger('click')
    await vi.waitFor(() => expect(wrapper.text()).toContain('Aucune requête envoyée'))
    // The button of the filters: the only one pressed or released in the console.
    const toggle = () => wrapper.find('[id^="console-panel-"] [aria-pressed]')
    expect(toggle().attributes('aria-label')).toBe('Filtrer')
    expect(wrapper.find('[aria-label="Action"]').exists()).toBe(false)

    await toggle().trigger('click')
    expect(toggle().attributes('aria-pressed')).toBe('true')
    expect(wrapper.find('[aria-label="Action"]').exists()).toBe(true)
    expect(useUserDisplayStore().display.console.filters_open).toBe(true)
    const debugTab = wrapper.findAll('[role="tab"]').find((tab) => tab.text() === 'Debug')!
    await debugTab.trigger('mousedown', { button: 0 })
    await vi.waitFor(() => expect(wrapper.find('[aria-label="Niveau"]').exists()).toBe(true))

    // Hidden, an active filter still shows on the button.
    await wrapper.find('[aria-label="Niveau"] button').trigger('click')
    await toggle().trigger('click')
    expect(wrapper.find('[aria-label="Niveau"]').exists()).toBe(false)
    expect(toggle().attributes('aria-label')).toBe('Filtrer (filtres actifs)')
    expect(toggle().classes()).toContain('text-primary')
    wrapper.unmount()
  })

  it('opens the console on its history, and closes it from the activity bar', async () => {
    window.localStorage.clear()
    const wrapper = mount(App)
    // A new editor starts with the console closed.
    const button = () => wrapper.find('nav button[aria-label="Console"]')
    await vi.waitFor(() => expect(button().attributes('aria-pressed')).toBe('false'))
    await button().trigger('click')
    await vi.waitFor(() => expect(wrapper.text()).toContain('Aucune requête envoyée'))
    // The button that clears the tab shown: nothing to clear in an empty list.
    expect(
      wrapper.find('[aria-label="Effacer l’historique de l’éditeur"]').attributes('disabled'),
    ).toBeDefined()
    const debugTab = wrapper.findAll('[role="tab"]').find((tab) => tab.text() === 'Debug')!
    await debugTab.trigger('mousedown', { button: 0 })
    await vi.waitFor(() => expect(wrapper.text()).toContain('Aucun message pour le moment'))
    expect(wrapper.find('[aria-label="Effacer le debug de l’éditeur"]').exists()).toBe(true)
    expect(useUserDisplayStore().display.console.tab).toBe('debug')
    expect(button().attributes('aria-pressed')).toBe('true')
    await button().trigger('click')
    expect(wrapper.text()).not.toContain('Aucune requête envoyée')
    expect(wrapper.find('[aria-controls^="console-panel-"]').exists()).toBe(false)
    await vi.waitFor(() =>
      expect(saveEditorDisplay).toHaveBeenLastCalledWith(
        1,
        expect.objectContaining({
          panels: expect.objectContaining({ console: { open: false, size: null } }),
        }),
        expect.anything(),
      ),
    )
    await wrapper.find('nav button[aria-label="Console"]').trigger('click')
    await vi.waitFor(() => expect(wrapper.text()).toContain('Aucun message pour le moment'))
    wrapper.unmount()
  })

  it('puts the account avatar, with the initials, in the top bar', async () => {
    const wrapper = mount(App)
    const bar = wrapper.find('header')
    await vi.waitFor(() => expect(bar.find('[aria-label="Compte"]').text()).toBe('AL'))
    expect(bar.find('[aria-label="Thème"]').exists()).toBe(true)
  })

  it('opens a new editor by the "Nouveau" button of the top bar', async () => {
    const wrapper = mount(App, { attachTo: document.body })
    const tabs = () => wrapper.findAll('[aria-label="Documents"] [role="tab"]')
    await vi.waitFor(() => expect(tabs()).toHaveLength(1))
    const button = wrapper.findAll('header button').find((item) => item.text() === 'Nouveau')
    // At the right of the bar, before the exports, its menu's chevron joined to it.
    expect(button!.element.parentElement?.parentElement).toBe(
      wrapper.find('header').element.lastElementChild,
    )
    expect(button!.classes()).toContain('bg-primary')
    await button!.trigger('click')
    await vi.waitFor(() => expect(tabs()).toHaveLength(2))
    wrapper.unmount()
  })
})
