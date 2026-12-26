import { afterEach, describe, expect, it } from 'vitest'

import { type VueWrapper, mount } from '@vue/test-utils'

import UiSelect from '../UiSelect.vue'

let wrapper: VueWrapper | null = null

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('UiSelect', () => {
  it('gives its class to its button, as Reka UI draws no element around it', () => {
    wrapper = mount(UiSelect, {
      attachTo: document.body,
      props: { items: [{ label: 'Clair', value: 'light' }], label: 'Thème', modelValue: 'light' },
      attrs: { class: 'w-38' },
    })
    const button = wrapper.find('button[aria-label="Thème"]')
    expect(button.classes()).toContain('w-38')
    // Its own classes stay.
    expect(button.classes()).toContain('rounded-control')
  })

  it('marks the current choice before its label, in bold, and draws the slot after each', async () => {
    Element.prototype.scrollIntoView = () => {}
    wrapper = mount(UiSelect, {
      attachTo: document.body,
      props: {
        items: [
          { label: 'Clair', value: 'light' },
          { label: 'Sombre', value: 'dark' },
        ],
        label: 'Thème',
        modelValue: 'dark',
      },
      slots: { after: ({ value }: { value: string | number }) => `(${value})` },
    })
    await wrapper.find('button').trigger('keydown', { key: 'Enter' })
    const choices = [...document.querySelectorAll('[role="option"]')]
    expect(choices.map((choice) => choice.textContent)).toEqual(['Clair(light)', 'Sombre(dark)'])
    expect(
      choices.map((choice) => choice.firstElementChild!.querySelector('svg') !== null),
    ).toEqual([false, true])
    expect(choices.map((choice) => choice.querySelector('.font-semibold')?.textContent)).toEqual([
      undefined,
      'Sombre',
    ])
  })
})
