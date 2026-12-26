import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import NotebookTitle from '../NotebookTitle.vue'
import { nameRefusal } from '../notebookName'

describe('nameRefusal', () => {
  it('names each character forbidden in the name of a file', () => {
    for (const character of '\\/:*?"<>|') {
      expect(nameRefusal(`a${character}b`)).toBe(`Caractère « ${character} » refusé`)
    }
    expect(nameRefusal('Été – 100 % (v2)')).toBeNull()
  })
})

describe('NotebookTitle', () => {
  it('is renamed by its pencil or a double click', async () => {
    const wrapper = mount(NotebookTitle, {
      attachTo: document.body,
      props: { name: 'Ventes', defaultName: 'Nouveau carnet', refusal: nameRefusal },
    })
    await wrapper.find('button').trigger('click')
    await wrapper.find('input').setValue('Ventes?')
    expect(wrapper.find('[role="status"]').text()).toContain('?')
    await wrapper.find('input').trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('rename')).toBeUndefined()
    await wrapper.find('input').setValue('Achats')
    await wrapper.find('input').trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('rename')).toEqual([['Achats']])

    // An empty name gives back the default one.
    await wrapper.find('h2').trigger('dblclick')
    await wrapper.find('input').setValue('')
    await wrapper.find('input').trigger('blur')
    expect(wrapper.emitted('rename')?.[1]).toEqual(['Nouveau carnet'])
    wrapper.unmount()
  })
})
