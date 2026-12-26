<!--
  Links between the cells, beside their list: an arrow from each cell to each
  one that reads it. Those of one cell, both from what it reads and to what
  reads it, are lit: in the primary color, above the others. The drawing is in steps of the spacing scale, as the rows it follows.
-->
<script setup lang="ts">
import { computed } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'

import type { NotebookLinks } from './cellLinks'

/**
 * Height of a row of the list, in steps: `h-8`.
 */
const ROW = 8

/**
 * Width of the drawing, in steps.
 */
const WIDTH = 6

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

/**
 * Arrows: they leave under the middle of the row read, and arrive above that
 * of the reader. Each one goes down its own lane, the shortest nearest to the
 * list: two arrows that meet on a row never share one.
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
    const start = (from + 0.5) * ROW + turn / 2
    const end = (to + 0.5) * ROW - turn / 2
    const out = Math.max(0.5, WIDTH - 2 - lane)
    return {
      key,
      lit,
      path:
        `M${WIDTH} ${start}H${out + 1}Q${out} ${start} ${out} ${start + turn}V${end - turn}` +
        `Q${out} ${end} ${out + 1} ${end}H${WIDTH - 0.5}m-0.75 -0.75l0.75 0.75l-0.75 0.75`,
    }
  })
  return {
    lit: drawn.filter((arc) => arc.lit),
    others: drawn.filter((arc) => !arc.lit),
  }
})
</script>

<template>
  <svg
    class="arcs shrink-0"
    :viewBox="`0 0 ${WIDTH} ${cells.length * ROW}`"
    :style="{ '--rows': cells.length }"
    aria-hidden="true"
  >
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
  inline-size: --spacing(6);
  block-size: calc(var(--rows) * --spacing(8));
  fill: none;
  stroke-width: var(--line-width);
}

.arcs path {
  vector-effect: non-scaling-stroke;
}
</style>
