<!--
  Protocol of a location, as a pill beside it: `file`, `https`, `memory`...
  The same pill shows wherever a database held in files appears, so that
  where it is read from stays in sight: a local file, a remote copy, a
  database in memory. A `UiBadge`, as the pill of a flavor
  (`ConnectionFlavorBadge.vue`).
-->
<script setup lang="ts">
import UiBadge from '@/components/ui/UiBadge.vue'

defineProps<{
  /**
   * Protocol to show, as the server reads it or as typed.
   */
  scheme: string
}>()
</script>

<template>
  <ui-badge tone="neutral" class="text-xs">{{ scheme }}</ui-badge>
</template>
