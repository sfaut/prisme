import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'

import { type VueWrapper, mount } from '@vue/test-utils'

import SplitGroup from '../SplitGroup.vue'
import SplitHandle from '../SplitHandle.vue'
import SplitPanel from '../SplitPanel.vue'

let wrapper: VueWrapper | null = null

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

/**
 * Style of a panel alone in a vertical group.
 *
 * @param props Properties of the panel.
 */
function panelStyle(props: InstanceType<typeof SplitPanel>['$props']): CSSStyleDeclaration {
  const Group = defineComponent({
    setup: () => () => h(SplitGroup, { direction: 'vertical' }, () => h(SplitPanel, props)),
  })
  wrapper = mount(Group)
  return (wrapper.find('#panel').element as HTMLElement).style
}

describe('SplitPanel', () => {
  it('fills the room left by the others', () => {
    expect(panelStyle({ id: 'panel', fill: true, size: 200 }).flex).toBe('1 1 0px')
  })

  it('takes its kept size, otherwise its default size', () => {
    expect(panelStyle({ id: 'panel', size: 200, defaultSize: '10rem' }).flex).toBe('0 1 200px')
    wrapper?.unmount()
    expect(panelStyle({ id: 'panel', size: null, defaultSize: '10rem' }).flex).toBe('0 1 10rem')
  })

  it('shares the room in equal parts without a default size nor a kept size', () => {
    expect(panelStyle({ id: 'panel', size: null }).flex).toBe('1 1 0px')
    wrapper?.unmount()
    expect(panelStyle({ id: 'panel', size: 120 }).flex).toBe('0 1 120px')
  })

  it('takes its folded size exactly when folded', () => {
    const style = panelStyle({ id: 'panel', size: null, folded: true, foldedSize: '3rem' })
    expect(style.flex).toBe('0 0 3rem')
  })

  it('holds its smallest size open only when asked', () => {
    expect(panelStyle({ id: 'panel', minSize: '8rem' }).minBlockSize).toBe('0px')
    wrapper?.unmount()
    expect(panelStyle({ id: 'panel', minSize: '8rem', holdMinSize: true }).minBlockSize).toBe(
      '8rem',
    )
    wrapper?.unmount()
    const folded = panelStyle({
      id: 'panel',
      minSize: '8rem',
      holdMinSize: true,
      folded: true,
      foldedSize: '0px',
    })
    expect(folded.minBlockSize).toBe('0px')
  })

  it('marks its group as resizing during the drag of a line, which it follows without a transition', async () => {
    const Group = defineComponent({
      setup: () => () =>
        h(SplitGroup, { direction: 'vertical' }, () => [
          h(SplitPanel, { id: 'panel', size: 120 }),
          h(SplitHandle, { controls: 'panel', tooltip: 'Ligne' }),
          h(SplitPanel, { id: 'fill', fill: true }),
        ]),
    })
    wrapper = mount(Group, { attachTo: document.body })
    const group = wrapper.find('.split-group')
    const handle = wrapper.find('[role="separator"]')
    // jsdom has neither the capture of the pointer nor its events.
    const element = handle.element as HTMLElement
    element.setPointerCapture = () => {}
    /**
     * Event of the main pointer.
     *
     * @param type Type of the event.
     */
    const pointer = (type: string) =>
      Object.assign(new MouseEvent(type, { button: 0, clientY: 100 }), {
        isPrimary: true,
        pointerId: 1,
      })
    expect(group.attributes('data-resizing')).toBeUndefined()
    element.dispatchEvent(pointer('pointerdown'))
    await nextTick()
    expect(group.attributes('data-resizing')).toBe('true')
    element.dispatchEvent(pointer('pointerup'))
    await nextTick()
    expect(group.attributes('data-resizing')).toBeUndefined()
  })

  it('marks itself and its group folding or unfolding until the end of its own transition', async () => {
    const folded = ref(false)
    const Group = defineComponent({
      setup: () => () =>
        h(SplitGroup, { direction: 'vertical' }, () =>
          h(SplitPanel, { id: 'panel', folded: folded.value, foldedSize: '0px' }, () =>
            h('div', { class: 'child' }),
          ),
        ),
    })
    wrapper = mount(Group, { attachTo: document.body })
    const panel = wrapper.find('#panel')
    const group = wrapper.find('.split-group')
    expect(panel.attributes('data-folding')).toBeUndefined()

    folded.value = true
    await nextTick()
    expect(panel.attributes('data-folding')).toBe('true')
    // The whole group animates while it folds.
    expect(group.attributes('data-folding')).toBe('true')
    // The end of a transition of its content does not count.
    wrapper.find('.child').element.dispatchEvent(new Event('transitionend', { bubbles: true }))
    await nextTick()
    expect(panel.attributes('data-folding')).toBe('true')
    panel.element.dispatchEvent(new Event('transitionend'))
    await nextTick()
    expect(panel.attributes('data-folding')).toBeUndefined()
    expect(group.attributes('data-folding')).toBeUndefined()

    folded.value = false
    await nextTick()
    expect(panel.attributes('data-folding')).toBe('true')
    panel.element.dispatchEvent(new Event('transitioncancel'))
    await nextTick()
    expect(panel.attributes('data-folding')).toBeUndefined()
  })

  it('lets the rule of the folding reach the lines of its group only', async () => {
    // The box of the zone grabbed leaves during the folding through the
    // selector `[data-folding] > .split-handle .split-hit` (`SplitHandle`,
    // ticket 56): the lines must stay children of the group's element.
    const folded = ref(false)
    const Group = defineComponent({
      setup: () => () =>
        h(SplitGroup, { direction: 'horizontal' }, () => [
          h(SplitPanel, { id: 'fill', fill: true }, () =>
            h(SplitGroup, { direction: 'vertical' }, () => [
              h(SplitPanel, { id: 'inner', fill: true }),
              h(SplitHandle, { controls: 'inner-end', tooltip: 'Ligne intérieure' }),
              h(SplitPanel, { id: 'inner-end' }),
            ]),
          ),
          h(SplitHandle, { controls: 'panel', tooltip: 'Ligne' }),
          h(SplitPanel, { id: 'panel', folded: folded.value, foldedSize: '0px' }),
        ]),
    })
    wrapper = mount(Group, { attachTo: document.body })
    const hidden = () =>
      [...document.querySelectorAll('[data-folding] > .split-handle .split-hit')].map((box) =>
        box.parentElement?.getAttribute('aria-controls'),
      )
    expect(hidden()).toEqual([])

    folded.value = true
    await nextTick()
    expect(hidden()).toEqual(['panel'])
  })

  it('ends the drag of a line removed while it is dragged', async () => {
    const shown = ref(true)
    const Group = defineComponent({
      setup: () => () =>
        h(SplitGroup, { direction: 'vertical' }, () => [
          h(SplitPanel, { id: 'fill', fill: true }),
          h(SplitPanel, { id: 'panel', size: 120 }),
          shown.value ? h(SplitHandle, { controls: 'panel', tooltip: 'Ligne' }) : null,
        ]),
    })
    wrapper = mount(Group, { attachTo: document.body })
    const element = wrapper.find('[role="separator"]').element as HTMLElement
    // jsdom has neither the capture of the pointer nor its events.
    element.setPointerCapture = () => {}
    element.dispatchEvent(
      Object.assign(new MouseEvent('pointerdown', { button: 0, clientY: 100 }), {
        isPrimary: true,
        pointerId: 1,
      }),
    )
    await nextTick()
    expect(wrapper.find('.split-group').attributes('data-resizing')).toBe('true')

    shown.value = false
    await nextTick()
    expect(wrapper.find('[role="separator"]').exists()).toBe(false)
    expect(wrapper.find('.split-group').attributes('data-resizing')).toBeUndefined()
  })
})
