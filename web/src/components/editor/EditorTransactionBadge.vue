<!--
  Badge of the transaction open on the session of an editor: at the right
  end of the editor's header, at the height of its buttons, until its
  COMMIT or ROLLBACK (`EditorView.vue`).
-->
<script setup lang="ts">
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
  <span
    v-tooltip="TIP"
    role="status"
    class="inline-flex h-8 shrink-0 items-center rounded-full bg-info/14 px-4 text-base font-medium whitespace-nowrap text-info"
  >
    <span class="text-trim-lower">Transaction ouverte</span>
  </span>
</template>
