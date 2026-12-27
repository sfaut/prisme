/**
 * The chart as a Vue component: its props are the input of the chart, its events those of the
 * chart. A change inside `spec`, `options` or reactive `data` draws again, once for all the
 * changes of a task: a row added, a value corrected.
 *
 * Watching every value of the data takes a time that grows with them, some tens of milliseconds
 * for 10,000 rows. Data that are not reactive (`shallowRef`, `markRaw`) or a source made of them,
 * `dataSource(rows)`, are not watched: they are drawn again when they are replaced.
 *
 * ```vue
 * <AbscisseChart :spec :data :options class="h-80" @pick="filterOn" />
 * ```
 */

import {
  defineComponent,
  h,
  isReactive,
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
import { isSource } from './data/dataSource'

export const AbscisseChart = defineComponent({
  name: 'AbscisseChart',
  props: {
    spec: { type: Object as PropType<ChartInput['spec']>, required: true },
    // Vue checks no type: the chart refuses what it cannot read, and says what it expects.
    data: { type: null as unknown as PropType<ChartInput['data']>, required: true },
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
      const { spec, data, options, format, describe } = props
      chart.value = createChart(element.value as HTMLElement, {
        spec,
        data: toRaw(data),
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
    const redraw = () => chart.value?.update({ data: toRaw(props.data) })
    watch(() => props.data, redraw)
    // Rows of values, or columns of values: two levels, and nothing under them.
    watch(() => (isReactive(props.data) && !isSource(props.data) ? props.data : null), redraw, {
      deep: 2,
    })
    watch([() => props.format, () => props.describe], ([format, describe]) =>
      chart.value?.update({ format, describe }),
    )

    expose({ toSvg: (size: Size) => chart.value?.toSvg(size) ?? '' })
    return () => h('div', { ref: 'element' })
  },
})
