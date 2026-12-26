<!--
  Links between the cells, beside their list: an arrow from each cell to each
  one that reads it. Those of one cell, both from what it reads and to what
  reads it, are lit: in the primary color, above the others.
  Each arrow goes down its own level, at the same gap from the next one: the
  preferences set how many there are, whose room is always kept, and the gap
  (decision 43). The drawing is in pixels, as the gap.
-->
<script setup lang="ts">
import { computed } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { useSettingsStore } from '@/stores/settings'
import { cssPixels } from '@/utils/cssLength'

import type { NotebookLinks } from './cellLinks'

/**
 * Height of a row of the list, in pixels: `h-12`.
 *
 * Fixed size: the path of an SVG only takes numbers, so the step of the theme
 * is read once (`docs/guides/DEVELOPER.md`, section "Lengths in pixels").
 */
const ROW = 12 * cssPixels('--spacing', 3)

/**
 * Radius of the bends, and size of the head of an arrow, in pixels.
 */
const BEND = 3

/**
 * Room between the nearest level and the list, in pixels: the bend, a straight
 * line, then the head.
 */
const APPROACH = 12

/**
 * Distance of an arrow from the middle of a row, in pixels: those that leave it
 * are under it, those that reach it above.
 */
const ASIDE = 1.5

const props = defineProps<{
  /**
   * Cells of the notebook, from the first to the last.
   */
  cells: NotebookCell[]
  /**
   * Links of the notebook.
   */
  links: NotebookLinks
  /**
   * Id of the cell whose links are lit, `null` for none.
   */
  litId: number | null
}>()

const settings = useSettingsStore()

/**
 * Width of the drawing, in pixels: every level, then the approach.
 */
const width = computed(
  () => (settings.notebook.linkLevels - 1) * settings.notebook.linkGap + APPROACH + 1,
)

/**
 * Arrows: they leave under the middle of the row read, and arrive above that
 * of the reader. Each one goes down its own level, the shortest nearest to the
 * list: two arrows that meet on a row never share one, but the last level, that
 * of all those that find no other.
 */
const arcs = computed(() => {
  const rank = new Map(props.cells.map((cell, index) => [cell.id, index]))
  const links = props.cells
    .flatMap((reader) => props.links.reads(reader.id).map((read) => ({ read, reader })))
    .filter(({ read, reader }) => read.id !== reader.id)
    .map(({ read, reader }) => ({
      key: `${read.id}-${reader.id}`,
      lit: read.id === props.litId || reader.id === props.litId,
      from: rank.get(read.id)!,
      to: rank.get(reader.id)!,
    }))
    .sort((a, b) => Math.abs(a.to - a.from) - Math.abs(b.to - b.from))
  const lanes: { from: number; to: number }[][] = []
  const drawn = links.map(({ key, lit, from, to }) => {
    const [first, last] = [Math.min(from, to), Math.max(from, to)]
    let lane = lanes.findIndex((taken) => taken.every((arc) => arc.to < first || arc.from > last))
    if (lane < 0) {
      lane = lanes.push([]) - 1
    }
    lanes[lane]!.push({ from: first, to: last })
    const turn = to > from ? 1 : -1
    const start = (from + 0.5) * ROW + turn * ASIDE
    const end = (to + 0.5) * ROW - turn * ASIDE
    const level = Math.min(lane, settings.notebook.linkLevels - 1)
    // In the middle of a pixel, as every line.
    const out = width.value - APPROACH - 0.5 - level * settings.notebook.linkGap
    const tip = width.value - 0.5
    const bend = turn * BEND
    return {
      key,
      lit,
      path:
        `M${width.value} ${start}H${out + BEND}Q${out} ${start} ${out} ${start + bend}` +
        `V${end - bend}Q${out} ${end} ${out + BEND} ${end}H${tip}` +
        `m${-BEND} ${-BEND}l${BEND} ${BEND}l${-BEND} ${BEND}`,
    }
  })
  return {
    lit: drawn.filter((arc) => arc.lit),
    others: drawn.filter((arc) => !arc.lit),
  }
})
</script>

<template>
  <svg class="arcs shrink-0" :width="width" :height="cells.length * ROW" aria-hidden="true">
    <!-- Lighter as a group: where two of them meet, they are no darker. -->
    <g class="stroke-fg-faint opacity-60">
      <path v-for="arc in arcs.others" :key="arc.key" :d="arc.path" />
    </g>
    <!-- Drawn last, above the others. -->
    <g class="stroke-primary">
      <path v-for="arc in arcs.lit" :key="arc.key" :d="arc.path" />
    </g>
  </svg>
</template>

<style scoped>
@reference "@/assets/main.css";

.arcs {
  fill: none;
  stroke-width: var(--line-width);
}
</style>
