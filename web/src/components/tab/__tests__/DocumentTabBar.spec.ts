import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { TabsRoot } from 'reka-ui'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { h } from 'vue'

import { useDocumentsStore } from '@/stores/documents'
import { useLibraryStore } from '@/stores/library'

import DocumentTabBar from '../DocumentTabBar.vue'

vi.mock('@/api/editors', () => ({ saveEditorDisplay: async () => {} }))

beforeEach(() => {
  setActivePinia(createPinia())
  const documents = useDocumentsStore()
  documents.documents = [1, 2].map((id) => ({
    kind: 'editor',
    id,
    name: `Editor ${id}`,
    connectionId: null,
    sql: '',
    saved: false,
  }))
  documents.activate(2)
})

/**
 * Bar of the tabs, in the tabs that hold it.
 */
function mountBar() {
  const wrapper = mount(TabsRoot, { slots: { default: () => h(DocumentTabBar) } })
  return { wrapper, bar: wrapper.findComponent(DocumentTabBar) }
}

/**
 * Presses Ctrl-K, then a second key, and returns the event of the second one.
 *
 * @param key Second key.
 */
function chord(key: string): KeyboardEvent {
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }))
  const second = new KeyboardEvent('keydown', { key, cancelable: true })
  window.dispatchEvent(second)
  return second
}

describe('DocumentTabBar', () => {
  it('marks each kind of document with its icon, and names its cross after its kind', () => {
    useDocumentsStore().documents.push({
      kind: 'notebook',
      id: 3,
      name: 'Ventes',
      saved: true,
      display: null,
    })
    const { wrapper } = mountBar()
    const tabs = wrapper.findAll('[role="tab"]')
    const marked = (icon: string) => tabs.map((tab) => tab.find(`svg.lucide-${icon}`).exists())
    expect(marked('file-code')).toEqual([true, true, false])
    expect(marked('notebook')).toEqual([false, false, true])
    // Drafts in italics, a saved document upright.
    expect(tabs.map((tab) => tab.find('span.truncate').classes('italic'))).toEqual([
      true,
      true,
      false,
    ])
    expect(wrapper.findAll('[aria-label="Fermer l’éditeur"]')).toHaveLength(2)
    expect(wrapper.findAll('[aria-label="Fermer le carnet"]')).toHaveLength(1)
    wrapper.unmount()
  })

  it('asks to close the active document with Ctrl-K then W', () => {
    const { wrapper, bar } = mountBar()
    expect(chord('w').defaultPrevented).toBe(true)
    expect(bar.emitted('close')).toEqual([[2]])

    // A W without Ctrl-K before it is typed text.
    const typed = new KeyboardEvent('keydown', { key: 'w', cancelable: true })
    window.dispatchEvent(typed)
    expect(typed.defaultPrevented).toBe(false)
    expect(bar.emitted('close')).toHaveLength(1)

    wrapper.unmount()
    expect(chord('w').defaultPrevented).toBe(false)
  })

  it('opens the library and saves the active document with their shortcuts', () => {
    const library = useLibraryStore()
    const show = vi.spyOn(library, 'show').mockResolvedValue()
    const save = vi.spyOn(library, 'save').mockResolvedValue()
    const { wrapper } = mountBar()
    chord('o')
    expect(show).toHaveBeenCalledOnce()
    chord('s')
    expect(save).toHaveBeenCalledExactlyOnceWith(2)
    wrapper.unmount()
  })
})
