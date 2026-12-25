import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'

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
})
