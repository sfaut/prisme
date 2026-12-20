import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

import type { Available } from '@/api/generated/Available'
import type { InstallInfo } from '@/api/generated/InstallInfo'
import type { UpdateInfo } from '@/api/generated/UpdateInfo'
import { useUpdateStore } from '@/stores/update'

import UpdatePill from '../UpdatePill.vue'

/**
 * A version published after the executable.
 */
const AVAILABLE: Available = {
  version: '0.21.0',
  published_at: '2026-12-18T10:00:00Z',
  size: 12_000_000,
  installable: true,
  ignored: false,
  notes_html: '<p>Notes</p>',
  breaking: [],
}

/**
 * Idle installation.
 */
const IDLE: InstallInfo = {
  phase: 'idle',
  version: '',
  received: 0,
  total: 0,
  error: '',
  waiting: false,
  busy: { statements: 0, transactions: 0, exports: 0 },
  block: null,
  can_revert: false,
}

/**
 * State of the updates with the given parts.
 *
 * @param available Version available.
 * @param install Installation.
 */
function state(available: Available | null, install: Partial<InstallInfo> = {}): UpdateInfo {
  return {
    enabled: true,
    current: '0.20.0',
    platform: 'windows-x86_64',
    checked_at: 1,
    error: '',
    available,
    install: { ...IDLE, ...install },
  }
}

beforeEach(() => {
  setActivePinia(createPinia())
  document.body.innerHTML = ''
})

describe('pill of the update', () => {
  it('is absent when no version is published', async () => {
    useUpdateStore().info = state(null)
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()

    expect(wrapper.find('button').exists()).toBe(false)
  })

  it('is absent when the user ignores the version', async () => {
    useUpdateStore().info = state({ ...AVAILABLE, ignored: true })
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()

    expect(wrapper.find('button').exists()).toBe(false)
  })

  it('names the version available', async () => {
    useUpdateStore().info = state(AVAILABLE)
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()

    expect(wrapper.find('button').text()).toBe('v0.21.0 disponible')
  })

  it('shows the share downloaded', async () => {
    useUpdateStore().info = state(AVAILABLE, {
      phase: 'downloading',
      received: 3_000_000,
      total: 12_000_000,
    })
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()

    expect(wrapper.find('button').text()).toMatch(/^Téléchargement 25\s%$/)
  })

  it('opens the popover with the notes and the actions', async () => {
    useUpdateStore().info = state(AVAILABLE)
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()

    await wrapper.find('button').trigger('click')
    await flushPromises()

    const text = document.body.textContent ?? ''
    expect(text).toContain('Prisme 0.21.0 est disponible')
    expect(text).toContain('Notes')
    expect(text).toContain('Télécharger')
    expect(text).toContain('Plus tard')
    expect(text).toContain('Ignorer cette version')
  })

  it('offers to install once the version is downloaded, and to confirm when work runs', async () => {
    const store = useUpdateStore()
    store.info = state(AVAILABLE, { phase: 'ready' })
    const wrapper = mount(UpdatePill, { attachTo: document.body })
    await flushPromises()
    await wrapper.find('button').trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('Installer et redémarrer')

    store.info = state(AVAILABLE, {
      phase: 'ready',
      busy: { statements: 2, transactions: 0, exports: 0 },
    })
    await flushPromises()

    expect(document.body.textContent).toContain('2 requêtes en cours')
    expect(document.body.textContent).toContain('Installer quand même')
  })
})
