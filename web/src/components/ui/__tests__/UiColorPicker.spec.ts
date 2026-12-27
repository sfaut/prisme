import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { shadesOf } from 'abscisse/palette'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

import UiColorPicker from '../UiColorPicker.vue'

let wrapper: VueWrapper<InstanceType<typeof UiColorPicker>>

beforeEach(async () => {
  wrapper = mount(UiColorPicker, {
    attachTo: document.body,
    props: {
      modelValue: '',
      'onUpdate:modelValue': (value: string) => void wrapper.setProps({ modelValue: value }),
      label: 'Couleur du titre',
      automatic: 'black',
      palette: [shadesOf('#217bf4')],
    },
  })
  await wrapper.get('button').trigger('click')
  await flushPromises()
})

afterEach(() => {
  wrapper.unmount()
})

/**
 * Clicks a choice of the popover.
 *
 * @param name Its accessible name, or its text.
 */
async function choose(name: string): Promise<void> {
  const choice = [...document.querySelectorAll<HTMLElement>('[role=radio]')].find(
    (radio) => radio.getAttribute('aria-label') === name || radio.textContent?.trim() === name,
  )
  choice!.click()
  await flushPromises()
}

describe('UiColorPicker', () => {
  it('gives a color of the palette, then the automatic one', async () => {
    await choose('Couleur 1')
    expect(wrapper.props('modelValue')).toBe('#217bf4')
    await choose('Couleur automatique')
    expect(wrapper.props('modelValue')).toBe('')
  })

  it('takes a code once it is whole', async () => {
    const code = document.querySelector<HTMLInputElement>('input[maxlength="7"]')!
    code.value = '#C0A3'
    code.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(wrapper.props('modelValue')).toBe('')
    code.value = '#C0A3F5'
    code.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(wrapper.props('modelValue')).toBe('#c0a3f5')
    expect(document.body.textContent).toContain('Peu visible sur un fond clair')
  })
})
