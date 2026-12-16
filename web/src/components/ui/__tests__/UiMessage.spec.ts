import { describe, expect, it } from 'vitest'

import { mount } from '@vue/test-utils'

import { after, quoted } from '@/api/messages'

import UiMessage from '../UiMessage.vue'

describe('UiMessage', () => {
  it('shows the text of Prisme, then the author and the answer preformatted', () => {
    const text = '  ^ under its word'
    const wrapper = mount(UiMessage, {
      props: {
        message: after('Requête refusée.', quoted('DuckDB a répondu (Parser Error)', text)),
      },
    })
    expect(wrapper.find('p').text()).toBe('Requête refusée.')
    expect(wrapper.find('figcaption').text()).toBe('DuckDB a répondu (Parser Error) :')
    // The text keeps its leading spaces, none of the template added.
    expect(wrapper.find('pre').element.textContent).toBe(text)
  })

  it('shows a text of Prisme alone, without a banner when it has no tone', () => {
    const wrapper = mount(UiMessage, { props: { message: 'Fichier exporté.' } })
    expect(wrapper.find('p').text()).toBe('Fichier exporté.')
    expect(wrapper.find('figure').exists()).toBe(false)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    expect(wrapper.find('button').exists()).toBe(false)
  })

  it('shows a message with a tone in a banner that closes until the message changes', async () => {
    const wrapper = mount(UiMessage, { props: { message: 'Session fermée.', tone: 'warning' } })
    expect(wrapper.find('[role="alert"]').exists()).toBe(true)
    await wrapper.find('button[aria-label="Fermer"]').trigger('click')
    expect(wrapper.emitted('close')).toHaveLength(1)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    await wrapper.setProps({ message: 'Session rouverte.' })
    expect(wrapper.find('[role="alert"]').exists()).toBe(true)
  })
})
