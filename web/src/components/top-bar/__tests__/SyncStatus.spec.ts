import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'

import { trackWrite } from '@/api/sync'

import SyncStatus from '../SyncStatus.vue'

describe('SyncStatus', () => {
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
