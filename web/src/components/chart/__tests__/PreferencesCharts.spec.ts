import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'

import type { ChartPreferences } from '@/api/generated/ChartPreferences'

import ChartPaletteEditor from '../ChartPaletteEditor.vue'
import PreferencesCharts from '../PreferencesCharts.vue'
import type { PaletteDraft } from '../settings/paletteDraft'

let wrapper: VueWrapper<InstanceType<typeof PreferencesCharts>>

/**
 * Mounts the section, its models following the changes.
 *
 * @param saved Settings saved.
 */
function mountSection(saved: ChartPreferences = { values: {}, palettes: [] }): void {
  wrapper = mount(PreferencesCharts, {
    attachTo: document.body,
    props: {
      modelValue: saved,
      'onUpdate:modelValue': (value: ChartPreferences) =>
        void wrapper.setProps({ modelValue: value }),
      draft: null,
      'onUpdate:draft': (value: PaletteDraft | null) => void wrapper.setProps({ draft: value }),
    },
  })
}

/**
 * Settings the section gives.
 */
function settings(): ChartPreferences {
  return wrapper.props('modelValue')
}

/**
 * Clicks a button found by its name.
 *
 * @param name Text or accessible name.
 */
async function click(name: string): Promise<void> {
  const found = wrapper
    .findAll('button')
    .find((button) => button.attributes('aria-label') === name || button.text() === name)
  await found!.trigger('click')
  await flushPromises()
}

afterEach(() => {
  wrapper.unmount()
})

describe('PreferencesCharts', () => {
  it('keeps a setting changed, and forgets it with the defaults', async () => {
    mountSection()
    await wrapper.find('[id="preferences-chart-line.width"]').setValue('4')
    expect(settings().values).toEqual({ 'line.width': 4 })
    await click('Valeurs de départ')
    expect(settings().values).toEqual({})
  })

  it('makes a palette from another, and uses it', async () => {
    mountSection()
    await click('Créer une palette à partir de Metabase')
    expect(wrapper.findComponent(ChartPaletteEditor).exists()).toBe(true)
    await click('Garder la palette')
    const [palette] = settings().palettes
    expect(palette?.name).toBe('Metabase, adaptée')
    expect(palette?.colors).toHaveLength(8)
    expect(settings().values).toEqual({ palette: palette?.id })
  })

  it('leaves the making of a palette without keeping it', async () => {
    mountSection()
    await click('Palette au hasard')
    await click('Revenir aux réglages')
    expect(settings()).toEqual({ values: {}, palettes: [] })
  })

  it('asks for a name before keeping a palette', async () => {
    mountSection()
    await click('Créer une palette')
    const keep = wrapper.findAll('button').find((button) => button.text() === 'Garder la palette')
    expect(keep?.attributes('disabled')).toBeDefined()
  })

  it('deletes the palette in use, and the charts take the default one', async () => {
    const colors: [string, string, string][] = [['#111111', '#222222', '#333333']]
    mountSection({
      values: { palette: 'own-1', digits: '2' },
      palettes: [{ id: 'own-1', name: 'Maison', colors }],
    })
    await click('Supprimer Maison')
    expect(settings()).toEqual({ values: { digits: '2' }, palettes: [] })
  })
})
