import { mount, type VueWrapper } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import { NO_CHART } from '@/api/querySession/state'
import type { ResultChart } from '@/api/generated/ResultChart'

import ChartPanel from '../ChartPanel.vue'
import ChartPanelRow from '../ChartPanelRow.vue'
import ChartPanelSeries from '../ChartPanelSeries.vue'
import { dataChoices } from '../data/choices'
import type { Field } from '../data/fields'
import type { ChartKind } from '../settings/kinds'

const FIELDS: Field[] = [
  { name: 'day', family: 'date' },
  { name: 'country', family: 'text' },
  { name: 'amount', family: 'decimal' },
]

/**
 * Mounts the settings of a chart.
 *
 * @param chart What is changed in it.
 * @param kind Its kind.
 */
function panel(chart: Partial<ResultChart> = {}, kind: ChartKind = 'bar') {
  const model = { ...NO_CHART, ...chart }
  return mount(ChartPanel, {
    props: {
      modelValue: model,
      kind,
      fields: FIELDS,
      choices: dataChoices(kind, FIELDS, model.values),
      period: 'month',
      below: { 'axes.grid': false },
      palettes: [],
      series: [
        { name: 'France', label: 'France', color: 'blue' },
        { name: 'Italy', label: 'Italy', color: 'red' },
      ],
      numericX: false,
    },
  })
}

/**
 * Names of the categories.
 *
 * @param wrapper Panel.
 */
const tabs = (wrapper: VueWrapper) =>
  wrapper.findAll('[role=tab]').map((tab) => tab.attributes('aria-label'))

/**
 * Last chart given by a panel.
 *
 * @param wrapper Panel.
 */
const last = (wrapper: VueWrapper) =>
  wrapper.emitted<[ResultChart]>('update:modelValue')!.at(-1)![0]

describe('ChartPanel', () => {
  it('shows the categories that the kind has a use for, the look first open', () => {
    const bars = panel()
    expect(tabs(bars)).toContain('Axes')
    expect(tabs(panel({}, 'pie'))).not.toContain('Axes')
    expect(bars.find('[role=tab][data-state=active]').attributes('aria-label')).toBe('Apparence')
  })

  it('gives back everything but the kind', async () => {
    const wrapper = panel({ values: { kind: 'bar', palette: 'x' }, colors: { France: '#ff0000' } })
    const reset = wrapper.findAll('button').find((button) => button.text() === 'Tout rétablir')!
    await reset.trigger('click')
    expect(last(wrapper)).toMatchObject({ values: { kind: 'bar' }, colors: {}, references: [] })
  })

  it('has nothing to give back in a chart left as it is', () => {
    expect(panel({ values: { kind: 'bar' } }).text()).not.toContain('Tout rétablir')
  })

  it('undoes the change of one setting', async () => {
    const wrapper = panel({ values: { size: true, interactive: false } })
    const row = wrapper
      .findAllComponents(ChartPanelRow)
      .find((one) => one.props('label') === 'Interactif')!
    expect(row.props('changed')).toBe(true)
    await row.find('button[aria-label="Rétablir : Interactif"]').trigger('click')
    expect(last(wrapper).values).toEqual({ size: true })
  })

  it('moves a series with the keyboard, and paints it', async () => {
    const wrapper = panel()
    const series = wrapper.findComponent(ChartPanelSeries)
    await series.find('button[aria-label^="Déplacer Italy"]').trigger('keydown', { key: 'ArrowUp' })
    expect(last(wrapper).values).toEqual({ seriesOrder: ['Italy', 'France'] })
    series.vm.$emit('update:colors', { Italy: '#00ff00' })
    expect(last(wrapper).colors).toEqual({ Italy: '#00ff00' })
  })

  it('leaves the ranks in their order', () => {
    expect(panel({}, 'ranking').find('button[aria-label^="Déplacer"]').exists()).toBe(false)
  })
})
