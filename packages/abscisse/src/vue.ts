/**
 * The chart as a Vue component: its props are the input of the chart, its events those of the
 * chart. A change inside the JSON of `spec` or of `options` draws again.
 *
 * ```vue
 * <AbscisseChart :spec :provider :options class="h-80" @pick="filterOn" />
 * ```
 */

import {
  defineComponent,
  h,
  onBeforeUnmount,
  onMounted,
  type PropType,
  shallowRef,
  toRaw,
  useTemplateRef,
  watch,
} from 'vue'

import { createChart } from './chart/createChart'
import type { Chart, ChartInput, ChartState, Picked } from './contracts/chart'
import type { Size } from './contracts/options'

export const AbscisseChart = defineComponent({
  name: 'AbscisseChart',
  props: {
    spec: { type: Object as PropType<ChartInput['spec']>, required: true },
    provider: { type: Object as PropType<ChartInput['provider']>, required: true },
    options: { type: Object as PropType<ChartInput['options']>, default: undefined },
    format: { type: Function as PropType<ChartInput['format']>, default: undefined },
    describe: { type: Function as PropType<ChartInput['describe']>, default: undefined },
  },
  emits: {
    pick: (picked: Picked) => 'x' in picked,
    state: (state: ChartState) => 'state' in state,
  },
  setup(props, { emit, expose }) {
    const element = useTemplateRef<HTMLElement>('element')
    const chart = shallowRef<Chart>()

    onMounted(() => {
      const { spec, provider, options, format, describe } = props
      chart.value = createChart(element.value as HTMLElement, {
        spec,
        provider: toRaw(provider),
        options,
        format,
        describe,
      })
      chart.value.on('pick', (picked) => emit('pick', picked))
      chart.value.on('state', (state) => emit('state', state))
    })
    onBeforeUnmount(() => chart.value?.destroy())

    watch(
      () => props.spec,
      (spec) => chart.value?.update({ spec }),
      { deep: true },
    )
    watch(
      () => props.options,
      (options) => chart.value?.update({ options }),
      { deep: true },
    )
    watch(
      () => props.provider,
      (provider) => chart.value?.update({ provider: toRaw(provider) }),
    )
    watch([() => props.format, () => props.describe], ([format, describe]) =>
      chart.value?.update({ format, describe }),
    )

    expose({ toSvg: (size: Size) => chart.value?.toSvg(size) ?? '' })
    return () => h('div', { ref: 'element' })
  },
})
