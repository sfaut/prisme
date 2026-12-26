import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { LibraryDocument } from '@/api/generated/LibraryDocument'
import { useLibraryStore } from '@/stores/library'

import LibraryCard from '../LibraryCard.vue'

beforeEach(() => {
  setActivePinia(createPinia())
})

/**
 * Draft of the library.
 */
const DRAFT: LibraryDocument = {
  kind: 'editor',
  id: 1,
  name: 'brouillon',
  description: '',
  connection_id: null,
  folder_id: null,
  badges: [],
  saved: false,
  open: true,
  updated_at: '2026-12-01T00:00:00Z',
  purge_at: '',
}

describe('LibraryCard', () => {
  it('saves a draft with a short button, its folder shown under Emplacement', () => {
    const store = useLibraryStore()
    const path = 'Ventes › Analyses trimestrielles › Paniers abandonnés par région'
    store.library = {
      folders: [{ id: 2, parent_id: null, name: path }],
      badges: [],
      documents: [DRAFT],
    }
    store.place = { kind: 'folder', id: 2 }
    store.savingId = DRAFT.id
    const wrapper = mount(LibraryCard, { props: { entry: DRAFT } })
    const labels = wrapper.findAll('button').map((button) => button.text())
    expect(labels).toEqual(['Enregistrer', 'Annuler'])
    expect(wrapper.find('dd').text()).toBe(path)
    wrapper.unmount()
  })

  it('refuses a name its file cannot take, for a notebook alone, which has no connection', async () => {
    const store = useLibraryStore()
    const notebook = { ...DRAFT, kind: 'notebook' as const, saved: true }
    store.library = { folders: [], badges: [], documents: [notebook] }
    const saveCard = vi.spyOn(store, 'saveCard').mockResolvedValue()
    const wrapper = mount(LibraryCard, { props: { entry: notebook } })
    expect(wrapper.text()).not.toContain('Connexion')
    const name = wrapper.find('input')
    await name.setValue('Ventes: 2026')
    await name.trigger('blur')
    expect(wrapper.find('[role="status"]').text()).toContain(':')
    expect(saveCard).not.toHaveBeenCalled()

    // An empty name gives back the default one.
    await name.setValue(' ')
    await name.trigger('blur')
    expect(saveCard).toHaveBeenCalledExactlyOnceWith(
      1,
      expect.objectContaining({ name: 'Nouveau carnet' }),
    )

    await wrapper.setProps({ entry: DRAFT })
    await name.setValue('Ventes: 2026')
    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('Connexion')
    wrapper.unmount()
  })
})
