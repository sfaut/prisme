import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import { plain } from '@/api/messages'
import { initialState } from '@/api/querySession/state'
import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'

import SessionNotices from '../SessionNotices.vue'

describe('SessionNotices', () => {
  it('shows nothing for an open session without error', () => {
    const wrapper = mount(SessionNotices, { props: { state: initialState() } })
    expect(wrapper.findAllComponents(UiMessage)).toHaveLength(0)
  })

  it('offers to open a closed session again, above its error', async () => {
    const state = { ...initialState(), status: 'closed' as const, error: plain('Refused') }
    const wrapper = mount(SessionNotices, { props: { state } })
    const tones = wrapper.findAllComponents(UiMessage).map((message) => message.props('tone'))
    expect(tones).toEqual(['warning', 'error'])

    await wrapper.findComponent(UiButton).trigger('click')
    expect(wrapper.emitted('reopen')).toHaveLength(1)
  })
})
