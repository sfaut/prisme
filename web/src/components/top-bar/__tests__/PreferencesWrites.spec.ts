import { describe, expect, it, vi } from 'vitest'

import { mount } from '@vue/test-utils'

import PreferencesWrites from '../PreferencesWrites.vue'

vi.mock('@/api/writeKinds', async (original) => ({
  ...(await original<typeof import('@/api/writeKinds')>()),
  fetchWriteKindStatements: async () => [],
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
    // CALL in the column of RENAME, before DROP in the page, on the row of
    // the procedures.
    expect(classesOf('CALL')).toContain('col-start-4')
    const wrapper = mount(PreferencesWrites, { props: { modelValue: [] } })
    const order = wrapper.findAll('input').map((input) => input.attributes('aria-label'))
    expect(order.indexOf('CALL')).toBeLessThan(order.indexOf('DROP PROCEDURE'))
    // The data: their verbs by rank.
    expect(classesOf('TRUNCATE TABLE')).toContain('col-start-5')
  })
})
