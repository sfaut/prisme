<!--
  Badge of the transaction open on the session of an editor: at the right
  end of the editor's header, at the height of its buttons, until its
  COMMIT or ROLLBACK (`EditorView.vue`). A transaction where a statement
  failed, which the engine keeps refusing until its ROLLBACK (PostgreSQL,
  DuckDB), shows in red (`docs/roadmaps/POSTGRESQL.md`, decision 51).
-->
<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import UiBadge from '@/components/ui/UiBadge.vue'
import { vTooltip } from '@/components/ui/tooltip'

const { t } = useI18n()

defineProps<{
  /**
   * Did a statement of the transaction fail?
   */
  failed: boolean
}>()

/**
 * Tooltip of the badge of an open transaction.
 */
const OPEN_TIP = computed(() => ({
  title: t('editor.transaction.open.title'),
  description: t('editor.transaction.open.description'),
}))

/**
 * Tooltip of the badge of a failed transaction.
 */
const FAILED_TIP = computed(() => ({
  title: t('editor.transaction.failed.title'),
  description: t('editor.transaction.failed.description'),
}))
</script>

<template>
  <ui-badge
    v-tooltip="failed ? FAILED_TIP : OPEN_TIP"
    role="status"
    :tone="failed ? 'error' : 'info'"
    large
    class="text-base"
  >
    {{ failed ? $t('editor.transaction.failed.badge') : $t('editor.transaction.open.badge') }}
  </ui-badge>
</template>
