<!--
  Banners of a query session, above the text it runs: session closed, with
  "Reconnecter", server older than the oldest version Prisme supports,
  databases of the source that could not be opened, each with why, and error
  of the session itself. Shared by the documents that run queries: the editor
  and the notebook. The banners have no frame of their own: they take their
  place among the elements of their parent, which spaces them.
-->
<script setup lang="ts">
import { computed } from 'vue'

import { serverLabel, unavailableWarning, versionWarning } from '@/api/connections'
import type { SessionState } from '@/api/querySession/state'

import UiButton from '@/components/ui/UiButton.vue'
import UiMessage from '@/components/ui/UiMessage.vue'

const props = defineProps<{
  /**
   * State of the session.
   */
  state: Pick<SessionState, 'status' | 'server' | 'error'>
}>()

const emit = defineEmits<{
  /**
   * The user opens the closed session again.
   */
  reopen: []
}>()

/**
 * Warning of a session opened on a server older than the oldest version
 * Prisme supports, `null` otherwise.
 */
const versionNotice = computed(() => {
  const { server } = props.state
  const warning = server ? versionWarning(server) : null
  return server && warning ? `${serverLabel(server)}\n${warning}` : null
})

/**
 * Warning of a session opened without some databases of its source, which
 * could not be opened, `null` otherwise.
 */
const databasesNotice = computed(() =>
  props.state.server ? unavailableWarning(props.state.server) : null,
)
</script>

<template>
  <ui-message
    v-if="state.status === 'closed'"
    tone="warning"
    :message="$t('editor.session.closed')"
  >
    <ui-button :label="$t('editor.session.reconnect')" @click="emit('reopen')" />
  </ui-message>
  <ui-message v-if="versionNotice" tone="warning" :message="versionNotice" />
  <ui-message v-if="databasesNotice" tone="warning" :message="databasesNotice" />
  <ui-message v-if="state.error" tone="error" :message="state.error" />
</template>
