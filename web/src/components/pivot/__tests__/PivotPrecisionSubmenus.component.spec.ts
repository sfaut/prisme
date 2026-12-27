import { afterEach, describe, expect, it } from 'vitest'

import { type VueWrapper, mount } from '@vue/test-utils'
import { nextTick } from 'vue'

import type { PivotClasses } from '@/api/generated/PivotClasses'
import type { DateSlice } from '../config/slices'
import { classesGroup } from '../pivotClassesMenu'
import PivotNumberSubmenu from '../PivotNumberSubmenu.vue'
import PivotSliceSubmenu from '../PivotSliceSubmenu.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

let wrapper: VueWrapper | null = null

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

/**
 * Types a text in the field of the submenu, confirmed by Enter.
 *
 * @param mounted Submenu.
 * @param text Text.
 */
async function type(mounted: VueWrapper, text: string): Promise<void> {
  await mounted.find('input').setValue(text)
  await mounted.find('input').trigger('keydown', { key: 'Enter' })
}

describe('PivotSliceSubmenu', () => {
  /**
   * Mounts the submenu, its slice following its changes.
   *
   * @param slice Slice of the element.
   */
  function mountSlice(slice: DateSlice | null) {
    const changes: DateSlice[] = []
    const mounted = mount(PivotSliceSubmenu, {
      props: {
        slice,
        units: ['month', 'date', 'hour', 'minute'],
        onChange: (next: DateSlice) => {
          changes.push(next)
          void mounted.setProps({ slice: next })
        },
      },
    })
    wrapper = mounted
    return { mounted, changes }
  }

  it('gives a slice once its number is typed, then follows its unit', async () => {
    const { mounted, changes } = mountSlice(null)
    // A unit alone is no slice yet.
    mounted.findComponent(UiSelect).vm.$emit('update:modelValue', 'hour')
    expect(changes).toEqual([])
    await type(mounted, ' 6 ')
    mounted.findComponent(UiSelect).vm.$emit('update:modelValue', 'month')
    await nextTick()
    expect(changes).toEqual([
      { every: 6, unit: 'hour' },
      { every: 6, unit: 'month' },
    ])
    expect(mounted.findComponent(UiSelect).text()).toBe('mois')
  })

  it('refuses an empty slice, and one beyond its largest number', async () => {
    const { mounted, changes } = mountSlice({ every: 15, unit: 'minute' })
    for (const text of ['0', '1.5', 'abc', '1000001']) {
      await type(mounted, text)
      expect(mounted.find('[role="alert"]').text()).toContain('Nombre entier de 1 à')
    }
    expect(changes).toEqual([])
    await type(mounted, '15')
    expect(mounted.find('[role="alert"]').exists()).toBe(false)
  })

  it('applies what is typed when it closes, and forgets it after Escape', async () => {
    const first = mountSlice(null)
    await first.mounted.find('input').setValue('30')
    first.mounted.unmount()
    expect(first.changes).toEqual([{ every: 30, unit: 'minute' }])
    const second = mountSlice(null)
    await second.mounted.find('input').setValue('30')
    await second.mounted.find('input').trigger('keydown', { key: 'Escape' })
    second.mounted.unmount()
    expect(second.changes).toEqual([])
  })
})

describe('PivotNumberSubmenu', () => {
  it('gives a number, and says why it refuses a text', async () => {
    const changes: string[] = []
    const mounted = mount(PivotNumberSubmenu, {
      props: { label: 'Nombre', onChange: (number: string) => changes.push(number) },
    })
    wrapper = mounted
    await type(mounted, '1,5')
    expect(mounted.find('[role="alert"]').text()).toContain('Un nombre est attendu')
    await type(mounted, '9'.repeat(39))
    expect(mounted.find('[role="alert"]').exists()).toBe(true)
    await type(mounted, '-1.5')
    expect(changes).toEqual(['-1.5'])
    expect(mounted.find('[role="alert"]').exists()).toBe(false)
  })
})

describe('classesGroup', () => {
  /**
   * Mounts the submenu of a line of the group.
   *
   * @param classes Classes of the level.
   * @param line Line of the group.
   */
  function mountLine(classes: PivotClasses | undefined, line: number) {
    const changes: (PivotClasses | undefined)[] = []
    const [group] = classesGroup('integer', classes, (next) => changes.push(next))
    const panel = group!.items[line]!.panel!
    const mounted = mount(PivotNumberSubmenu, { props: panel.props as never })
    wrapper = mounted
    return { mounted, changes, items: group!.items }
  }

  it('is offered to numbers only, its bounds once there are classes', () => {
    expect(classesGroup('text', undefined, () => {})).toEqual([])
    expect(mountLine(undefined, 1).items).toHaveLength(3)
    expect(mountLine({ count: 20 }, 1).items).toHaveLength(5)
  })

  it('takes a number of classes or a width, which replace each other', async () => {
    const count = mountLine({ width: '10', min: '0' }, 1)
    await type(count.mounted, '0')
    await type(count.mounted, '12')
    expect(count.changes).toEqual([{ count: 12, min: '0' }])
    count.mounted.unmount()
    const width = mountLine({ count: 12 }, 2)
    await type(width.mounted, '0')
    await type(width.mounted, '0.5')
    expect(width.changes).toEqual([{ width: '0.5' }])
  })

  it('keeps the lowest value under the highest, and takes an empty one back', async () => {
    const { mounted, changes } = mountLine({ width: '10', min: '0', max: '100' }, 3)
    await type(mounted, '100')
    expect(mounted.find('[role="alert"]').exists()).toBe(true)
    await type(mounted, '')
    expect(changes).toEqual([{ width: '10', max: '100' }])
  })
})
