import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { flushPromises, mount } from '@vue/test-utils'

import { MYSQL_CAPABILITIES, MYSQL_SOURCE } from '@/api/__tests__/capabilities'
import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'

import { useDocumentsStore } from '@/stores/documents'

import TopBar from '../TopBar.vue'

/**
 * Saved MySQL connection named "Production".
 */
const PRODUCTION: ConnectionSummary = {
  id: 7,
  name: 'Production',
  engine: 'mysql',
  capabilities: MYSQL_CAPABILITIES,
  settings: {
    family: 'server',
    host: 'db.lan',
    port: 3306,
    username: 'root',
    database_name: '',
    tls_mode: 'prefer',
    tls_authority: '',
  },
  init_sql: '',
  session_timeout_minutes: 5,
  show_system_schemas: false,
  probe: null,
  created_at: '2026-12-10T10:00:00.000Z',
}

const createEditor = vi.hoisted(() =>
  vi.fn<(typeof import('@/api/editors'))['createEditor']>(async (connectionId) => ({
    id: 1,
    name: '',
    connection_id: connectionId,
    sql: '',
    display: null,
    saved: false,
  })),
)

const createNotebook = vi.hoisted(() =>
  vi.fn<(typeof import('@/api/notebooks'))['createNotebook']>(async (name) => ({
    id: 2,
    name,
    saved: false,
    display: null,
  })),
)

const notebooksFlavor = vi.hoisted(() =>
  vi.fn<(typeof import('@/api/engines'))['notebooksFlavor']>(async () => 'duckdb'),
)

vi.mock('@/api/connections', () => ({ listConnections: async () => [PRODUCTION] }))
vi.mock('@/api/editors', () => ({ createEditor }))
vi.mock('@/api/notebooks', () => ({ createNotebook }))
vi.mock('@/api/engines', () => ({ notebooksFlavor }))
vi.mock('@/api/navigator', () => ({
  fetchNamespaces: async () => ({
    source: MYSQL_SOURCE,
    namespaces: [
      { namespace: ['information_schema'], system: true, comment: '' },
      { namespace: ['shop'], system: false, comment: '' },
    ],
  }),
}))
vi.mock('@/api/version', () => ({ getVersion: async () => ({ version: '1.2.3' }) }))
vi.mock('@/api/profile', () => ({
  getProfile: async () => ({ email: 'ada@example.com', first_name: 'Ada', last_name: 'Lovelace' }),
}))
vi.mock('@/api/update', () => ({
  getUpdate: async () => {
    throw new Error('no server')
  },
  getUpdateSettings: async () => ({
    check: true,
    mode: 'offer',
    ignored_version: '',
    seen_version: '',
  }),
}))
vi.mock('@/api/exports', () => ({
  listExports: async () => ({ exports: [], orphans: { count: 0, bytes: 0 } }),
  followExports: () => () => {},
}))

/**
 * Choice of the open menus with this label.
 *
 * @param label Label of the choice.
 */
function choice(label: string): HTMLElement {
  const found = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (item) => item.textContent?.trim() === label,
  )
  if (found === undefined) {
    throw new Error(`no choice "${label}"`)
  }
  return found
}

/**
 * Sends a key to an element, as the keyboard would.
 *
 * @param element Element that has the focus.
 * @param key Key pressed.
 */
function press(element: Element, key: string): void {
  element.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
}

beforeEach(() => {
  setActivePinia(createPinia())
  createEditor.mockClear()
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('"Nouveau ▸ Carnet" of the top bar', () => {
  it('opens a notebook under the default name', async () => {
    const wrapper = mount(TopBar, { attachTo: document.body })
    await flushPromises()
    press(wrapper.find('[aria-label="Choisir quoi créer"]').element, 'Enter')
    await vi.waitFor(() => choice('Carnet'))
    choice('Carnet').click()
    await flushPromises()
    expect(createNotebook).toHaveBeenCalledExactlyOnceWith('Nouveau carnet')
    expect(useDocumentsStore().active).toEqual({
      kind: 'notebook',
      id: 2,
      name: 'Nouveau carnet',
      saved: false,
      display: null,
    })
    await vi.waitFor(() => expect(document.querySelector('[role="menuitem"]')).toBeNull())
    wrapper.unmount()
  })

  it('is missing from a build without the engine of the notebooks', async () => {
    notebooksFlavor.mockResolvedValueOnce(null)
    const wrapper = mount(TopBar, { attachTo: document.body })
    await flushPromises()
    press(wrapper.find('[aria-label="Choisir quoi créer"]').element, 'Enter')
    await vi.waitFor(() => choice('Éditeur'))
    expect(() => choice('Carnet')).toThrow('no choice "Carnet"')
    wrapper.unmount()
  })
})

describe('"Nouveau ▸ Éditeur" of the top bar', () => {
  it('opens an editor on a connection, or on one of its databases', async () => {
    const wrapper = mount(TopBar, { attachTo: document.body })
    await flushPromises()
    const chevron = wrapper.find('[aria-label="Choisir quoi créer"]')

    press(chevron.element, 'Enter')
    await vi.waitFor(() => choice('Éditeur'))
    press(choice('Éditeur'), 'ArrowRight')
    await vi.waitFor(() => choice('Production'))
    press(choice('Production'), 'ArrowRight')
    await vi.waitFor(() => choice('shop'))
    expect(() => choice('information_schema')).toThrow('no choice "information_schema"')

    choice('shop').click()
    await flushPromises()
    expect(createEditor).toHaveBeenLastCalledWith(7, ['shop'])

    press(chevron.element, 'Enter')
    await vi.waitFor(() => choice('Éditeur'))
    press(choice('Éditeur'), 'ArrowRight')
    await vi.waitFor(() => choice('Production'))
    choice('Production').click()
    await flushPromises()
    expect(createEditor).toHaveBeenLastCalledWith(7, [])
    await vi.waitFor(() => expect(document.querySelector('[role="menuitem"]')).toBeNull())
    wrapper.unmount()
  })
})
