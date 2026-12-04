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
  it('puts each verb in its column, a kind of several verbs over all of them', () => {
    expect(classesOf('DROP TABLE')).toContain('col-start-5')
    expect(classesOf('DROP VIEW')).toContain('col-start-5')
    // CREATE, ALTER, DROP of the schemas: from the column of CREATE to that of DROP.
    expect(classesOf('CREATE / ALTER / DROP SCHEMA')).toEqual(
      expect.arrayContaining(['col-start-2', 'col-span-4']),
    )
    // The data: their verbs by rank.
    expect(classesOf('TRUNCATE TABLE')).toContain('col-start-5')
  })
})
