<!--
  A chart in the interface: Abscisse with the settings of the user, the
  numbers, the dates and the messages in the language shown, and the colors of
  the theme (`--abscisse-*` of `main.css`). Every place that draws a chart goes
  through it.
-->
<script setup lang="ts">
import {
  type ChartData,
  type ChartSpec,
  type ChartState,
  mergeOptions,
  type Picked,
  type Reference,
  type Size,
} from 'abscisse'
import { AbscisseChart } from 'abscisse/vue'
import { computed, useTemplateRef } from 'vue'

import type { ChartPalette } from '@/api/generated/ChartPalette'
import { colorMode } from '@/utils/colorMode'

import { describeChart } from './messages'
import { chartFormat } from './numbers'
import type { ChartKind } from './settings/kinds'
import { type ChartValues, chartOptions } from './settings/values'

const props = defineProps<{
  /**
   * Kind chosen: a donut is a pie for Abscisse.
   */
  kind: ChartKind
  /**
   * What to draw.
   */
  spec: ChartSpec
  /**
   * The figures, or the source that reads them.
   */
  data: ChartData
  /**
   * Settings changed: those of the preferences, then those of the chart over
   * them.
   */
  values: ChartValues
  /**
   * Palettes of the user.
   */
  palettes: readonly ChartPalette[]
  /**
   * Currency of the figures; absent, none.
   */
  currency?: string
  /**
   * Title and subtitle above the chart; absent, those of the settings.
   */
  title?: string
  subtitle?: string
  /**
   * Color chosen for some series, by their name.
   */
  colors?: Record<string, string>
  /**
   * Lines drawn at fixed values.
   */
  references?: readonly Reference[]
}>()

const emit = defineEmits<{
  /**
   * Click on a mark.
   */
  pick: [picked: Picked]
  /**
   * The chart waits, is drawn, has nothing to draw, or cannot be drawn.
   */
  state: [state: ChartState]
}>()

/**
 * Settings of the drawing. Made again with the theme too: a text over a color
 * is light or dark after the background.
 */
const options = computed(() => {
  void colorMode.value
  const { kind, values, palettes, title, subtitle, colors, references } = props
  return mergeOptions(chartOptions(kind, values, palettes), {
    title: { text: title },
    subtitle: { text: subtitle },
    colorsByName: colors,
    references: references && [...references],
  })
})

/**
 * Texts of the values.
 */
const format = computed(() => chartFormat(props.spec, props.values, props.currency))

/**
 * The chart in the page, for its export.
 */
const chart = useTemplateRef<{ toSvg: (size: Size) => string }>('chart')

defineExpose({
  /**
   * The drawing as a text, for an export.
   */
  toSvg: (size: Size) => chart.value?.toSvg(size) ?? '',
})
</script>

<template>
  <abscisse-chart
    ref="chart"
    :spec
    :data
    :options
    :format
    :describe="describeChart"
    @pick="emit('pick', $event)"
    @state="emit('state', $event)"
  />
</template>
