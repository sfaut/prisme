import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UiSettingGroup from '../UiSettingGroup.vue'
import UiSettingNumber from '../UiSettingNumber.vue'

describe('UiSettingGroup', () => {
  it('is a section named by its title', () => {
    const group = mount(UiSettingGroup, { props: { title: 'Copies', description: 'Gardées.' } })
    const title = group.get('h4')
    expect(title.text()).toBe('Copies')
    expect(group.get('section').attributes('aria-labelledby')).toBe(title.attributes('id'))
  })
})

describe('UiSettingNumber', () => {
  it('names its field, keeps its bounds and gives a number', async () => {
    const row = mount(UiSettingNumber, {
      props: {
        id: 'width',
        label: 'Largeur',
        description: 'De 1 à 6.',
        unit: 'pixels',
        min: 1,
        max: 6,
        modelValue: 2,
      },
    })
    const field = row.get('input')
    expect(row.get('label').attributes('for')).toBe('width')
    expect(field.attributes()).toMatchObject({ id: 'width', min: '1', max: '6', type: 'number' })
    await field.setValue('4')
    expect(row.emitted('update:modelValue')).toEqual([[4]])
  })
})
