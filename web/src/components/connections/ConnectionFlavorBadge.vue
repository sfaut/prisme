<!--
  Badge of the flavor of a connection's source (`mysql`, `mariadb`,
  `postgresql`, `clickhouse`, `sqlite`, `duckdb`): a pill tinted in the engine's colors, whose tooltip gives the
  name and the version of the source. Shown after the name of a source in
  the navigator, and of the connection in the connections manager. A
  `UiBadge`, as the pill of a protocol (`ConnectionSchemeBadge.vue`).
-->
<script setup lang="ts">
import { computed } from 'vue'

import { serverName } from '@/api/flavors'
import type { Flavor } from '@/api/generated/Flavor'

import UiBadge from '@/components/ui/UiBadge.vue'
import { vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Flavor of the server.
   */
  flavor: Flavor
  /**
   * Version of the server (raw result of `SELECT VERSION()`), `null` if unknown.
   */
  version: string | null
}>()

/**
 * Tooltip: name and version of the server.
 */
const tooltip = computed(() => serverName(props.flavor, props.version))
</script>

<template>
  <ui-badge v-tooltip="tooltip" class="flavor-badge text-xs" :data-flavor="flavor">
    {{ flavor }}
  </ui-badge>
</template>

<style scoped>
/* Pill tinted in the engine's colors. */
.flavor-badge {
  &[data-flavor='mysql'] {
    background: var(--badge-mysql-bg);
    color: var(--badge-mysql);
  }

  &[data-flavor='mariadb'] {
    background: var(--badge-mariadb-bg);
    color: var(--badge-mariadb);
  }

  &[data-flavor='postgresql'] {
    background: var(--badge-postgresql-bg);
    color: var(--badge-postgresql);
  }

  &[data-flavor='clickhouse'] {
    background: var(--badge-clickhouse-bg);
    color: var(--badge-clickhouse);
  }

  &[data-flavor='sqlite'] {
    background: var(--badge-sqlite-bg);
    color: var(--badge-sqlite);
  }

  &[data-flavor='duckdb'] {
    background: var(--badge-duckdb-bg);
    color: var(--badge-duckdb);
  }
}
</style>
