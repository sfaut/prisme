import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'

import { clearPending, markPending, trackWrite } from '@/api/sync'

import SyncStatus from '../SyncStatus.vue'

describe('SyncStatus', () => {
  it('tells a change waiting for its delay from a save under way', async () => {
    const wrapper = mount(SyncStatus)
    const status = () => wrapper.find('[role="status"]')

    markPending('test:change')
    await nextTick()
    expect(status().attributes('aria-label')).toBe('Modifications en attente d’enregistrement')

    let answer = () => {}
    const write = trackWrite(new Promise<void>((resolve) => (answer = resolve)))
    await nextTick()
    expect(status().attributes('aria-label')).toBe('Enregistrement dans la base locale…')

    answer()
    await write
    clearPending('test:change')
    await nextTick()
    expect(status().attributes('aria-label')).toBe('Synchronisé avec la base locale')
    wrapper.unmount()
  })

  it('gives the cause of a refused write under its state, until a write is accepted', async () => {
    const wrapper = mount(SyncStatus)
    const status = () => wrapper.find('[role="status"]')

    await trackWrite(Promise.reject(new Error('Texte de l’éditeur trop volumineux.'))).catch(
      () => {},
    )
    await nextTick()
    expect(status().attributes('data-tooltip')).toBe(
      'Échec de l’enregistrement dans la base locale',
    )
    expect(status().attributes('data-tooltip-description')).toBe(
      'Texte de l’éditeur trop volumineux.',
    )

    await trackWrite(Promise.resolve(undefined))
    await nextTick()
    expect(status().attributes('data-tooltip')).toBe('Synchronisé avec la base locale')
    expect(status().attributes('data-tooltip-description')).toBeUndefined()
    wrapper.unmount()
  })
})
