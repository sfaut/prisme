<!--
  What a palette is worth for the eye: colors hard to see on a light or on a
  dark background, colors that look alike, pairs that a color-blind reader
  mixes. These remarks forbid nothing.
-->
<script setup lang="ts">
import { LEAST_DISTANCE, distance, measurePalette } from 'abscisse/palette'
import { CircleCheck, TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * Distance under which two colors look alike for every reader: more than for
 * the pairs of a color-blind one, whom the order of the series still helps.
 */
const ALIKE = LEAST_DISTANCE + 4

/**
 * Pairs shown for each remark, the closest first.
 */
const MOST_PAIRS = 4

const props = defineProps<{
  /**
   * Colors of the palette, without their shades.
   */
  colors: readonly string[]
}>()

const { t } = useI18n()

/**
 * Remarks, each with the colors it is about, in groups.
 */
const remarks = computed(() => {
  const { weakLight, weakDark, mixed } = measurePalette(props.colors)
  const alike = props.colors.flatMap((one, rank) =>
    props.colors
      .slice(rank + 1)
      .filter((other) => distance(one, other) < ALIKE)
      .map((other) => [one, other]),
  )
  return [
    { text: t('chart.legibility.weak_light'), groups: weakLight.map((color) => [color]) },
    { text: t('chart.legibility.weak_dark'), groups: weakDark.map((color) => [color]) },
    { text: t('chart.legibility.close'), groups: alike.slice(0, MOST_PAIRS) },
    { text: t('chart.legibility.mixed'), groups: mixed.slice(0, MOST_PAIRS) },
  ].filter(({ groups }) => groups.length > 0)
})
</script>

<template>
  <section class="flex flex-col gap-3" :aria-label="$t('chart.legibility.title')">
    <h4 class="font-semibold text-fg-strong">{{ $t('chart.legibility.title') }}</h4>
    <p v-if="remarks.length === 0" class="flex items-start gap-3">
      <CircleCheck class="size-5 shrink-0 text-success" aria-hidden="true" />
      {{ $t('chart.legibility.good') }}
    </p>
    <template v-else>
      <ul class="flex flex-col gap-3">
        <li v-for="remark in remarks" :key="remark.text" class="flex items-start gap-3">
          <TriangleAlert class="size-5 shrink-0 text-warning" aria-hidden="true" />
          <span class="flex min-w-0 flex-1 flex-col gap-2">
            <span class="text-fg-strong">{{ remark.text }}</span>
            <span class="flex flex-wrap gap-3" aria-hidden="true">
              <span v-for="(group, rank) in remark.groups" :key="rank" class="flex gap-1">
                <span
                  v-for="color in group"
                  :key="color"
                  class="size-4 rounded-full"
                  :style="{ backgroundColor: color }"
                />
              </span>
            </span>
          </span>
        </li>
      </ul>
      <p class="text-sm text-fg-secondary">{{ $t('chart.legibility.note') }}</p>
    </template>
  </section>
</template>
