<!--
  Badge of the transaction open on the session of an editor: at the right
  end of the editor's header, at the height of its buttons, until its
  COMMIT or ROLLBACK (`EditorView.vue`). A transaction where a statement
  failed, which the engine keeps refusing until its ROLLBACK (PostgreSQL,
  DuckDB), shows in red (`docs/ROADMAP-POSTGRESQL.md`, decision 51).
-->
<script setup lang="ts">
import UiBadge from '@/components/ui/UiBadge.vue'
import { vTooltip } from '@/components/ui/tooltip'

defineProps<{
  /**
   * Did a statement of the transaction fail?
   */
  failed: boolean
}>()

/**
 * Tooltip of the badge of an open transaction.
 */
const OPEN_TIP = {
  title: 'Valider par COMMIT, annuler par ROLLBACK',
  description: 'Fermer la session annule aussi la transaction',
}

/**
 * Tooltip of the badge of a failed transaction.
 */
const FAILED_TIP = {
  title: 'Annuler par ROLLBACK',
  description:
    'Une requête de la transaction a échoué : le moteur refuse les suivantes jusqu’au ROLLBACK',
}
</script>

<template>
  <ui-badge
    v-tooltip="failed ? FAILED_TIP : OPEN_TIP"
    role="status"
    :tone="failed ? 'error' : 'info'"
    large
    class="text-base"
  >
    {{ failed ? 'Transaction en échec' : 'Transaction ouverte' }}
  </ui-badge>
</template>
