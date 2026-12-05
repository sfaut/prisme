<!--
  Badge of the transaction open on the session of an editor: at the right
  end of the editor's header, at the height of its buttons, until its
  COMMIT or ROLLBACK (`EditorView.vue`).
-->
<script setup lang="ts">
import UiBadge from '@/components/ui/UiBadge.vue'
import { vTooltip } from '@/components/ui/tooltip'

/**
 * Tooltip of the badge.
 */
const TIP = {
  title: 'Valider par COMMIT, annuler par ROLLBACK',
  description: 'Fermer la session annule aussi la transaction',
}
</script>

<template>
  <ui-badge v-tooltip="TIP" role="status" tone="info" large class="text-base">
    Transaction ouverte
  </ui-badge>
</template>
