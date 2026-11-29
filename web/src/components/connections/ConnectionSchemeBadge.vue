<!--
  Protocol of a location, as a pill beside it: `file`, `https`, `memory`...
  The same pill shows wherever a database held in files appears, so that
  where it is read from stays in sight: a local file, a remote copy, a
  database in memory. Same dimensions and font as the pill of a flavor
  (`ConnectionFlavorBadge.vue`).
-->
<script setup lang="ts">
defineProps<{
  /**
   * Protocol to show, as the server reads it or as typed.
   */
  scheme: string
}>()
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center rounded-full bg-fg-secondary/15 px-2 py-1 text-xs font-medium text-fg-secondary"
  >
    <span class="text-trim-lower">{{ scheme }}</span>
  </span>
</template>
