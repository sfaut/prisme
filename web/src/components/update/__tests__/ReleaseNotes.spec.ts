import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'

import ReleaseNotes from '../ReleaseNotes.vue'

afterEach(() => {
  vi.restoreAllMocks()
})

describe('release notes', () => {
  it('shows the HTML of the server', () => {
    const wrapper = mount(ReleaseNotes, { props: { html: '<h2>Added</h2><ul><li>One</li></ul>' } })

    expect(wrapper.find('h2').text()).toBe('Added')
    expect(wrapper.findAll('li')).toHaveLength(1)
  })

  it('runs nothing of a script given as text', () => {
    const wrapper = mount(ReleaseNotes, {
      props: { html: '<p>&lt;script&gt;window.__ran = true&lt;/script&gt;</p>' },
    })

    expect(wrapper.text()).toContain('<script>window.__ran = true</script>')
    expect((window as unknown as { __ran?: boolean }).__ran).toBeUndefined()
    expect(wrapper.find('script').exists()).toBe(false)
  })

  it('opens a link of the web in another tab, away from the page', async () => {
    const open = vi.spyOn(window, 'open').mockReturnValue(null)
    const wrapper = mount(ReleaseNotes, {
      props: { html: '<p><a href="https://github.com/sfaut/prisme/issues/1">#1</a></p>' },
    })

    await wrapper.find('a').trigger('click')

    expect(open).toHaveBeenCalledWith(
      'https://github.com/sfaut/prisme/issues/1',
      '_blank',
      'noopener,noreferrer',
    )
  })
})
