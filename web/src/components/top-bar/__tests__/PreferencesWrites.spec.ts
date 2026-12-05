import { describe, expect, it, vi } from 'vitest'

import { mount } from '@vue/test-utils'

import PreferencesWrites from '../PreferencesWrites.vue'

vi.mock('@/api/engines', async (original) => ({
  ...(await original<typeof import('@/api/engines')>()),
  fetchEngines: async () => [],
}))

/**
 * Classes of the box of the kind whose statement is `statement`.
 *
 * @param statement Statement of the kind, its accessible name.
 */
function classesOf(statement: string): string[] {
  const wrapper = mount(PreferencesWrites, { props: { modelValue: [] } })
  return wrapper
    .find(`input[aria-label="${statement}"]`)
    .element.parentElement!.className.split(' ')
}

describe('PreferencesWrites', () => {
  it('puts each verb in its column', () => {
    expect(classesOf('DROP TABLE')).toContain('col-start-5')
    expect(classesOf('DROP VIEW')).toContain('col-start-5')
    expect(classesOf('CREATE SCHEMA')).toContain('col-start-2')
    expect(classesOf('ALTER SCHEMA')).toContain('col-start-3')
    expect(classesOf('DROP SCHEMA')).toContain('col-start-5')
    // The data: their verbs by rank.
    expect(classesOf('TRUNCATE TABLE')).toContain('col-start-5')
  })
})
