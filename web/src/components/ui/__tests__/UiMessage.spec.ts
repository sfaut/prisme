import { describe, expect, it } from 'vitest'

import { mount } from '@vue/test-utils'

import { quoted } from '@/api/messages'

import UiMessage from '../UiMessage.vue'

describe('UiMessage', () => {
  it('shows the sentence of Prisme, then the author and the text quoted as written', () => {
    const text = '  ^ under its word'
    const wrapper = mount(UiMessage, {
      props: { text: `Requête refusée.\n\n${quoted('DuckDB a répondu (Parser Error)', text)}` },
    })
    expect(wrapper.find('p').text()).toBe('Requête refusée.')
    expect(wrapper.find('figcaption').text()).toBe('DuckDB a répondu (Parser Error) :')
    // The text keeps its leading spaces, none of the template added.
    expect(wrapper.find('blockquote').element.textContent).toBe(text)
  })

  it('shows a message without a quote as its sentences alone', () => {
    const wrapper = mount(UiMessage, { props: { text: 'Fichier exporté.' } })
    expect(wrapper.find('p').text()).toBe('Fichier exporté.')
    expect(wrapper.find('figure').exists()).toBe(false)
  })
})
