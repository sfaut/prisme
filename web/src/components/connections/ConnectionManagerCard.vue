<!--
  Card of the saved connection shown in the connections manager, above its
  form: the icon of its engine, its name with the flavor of its source, its
  server and its state, the location and the attached databases of a source
  held in files, then the buttons to test, duplicate and delete it.
-->
<script setup lang="ts">
import { CopyPlus, PlugZap, Trash2 } from '@lucide/vue'
import { computed } from 'vue'

import { serverName } from '@/api/flavors'
import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'

import { attachedText, connectedText, filesOf, placeOf } from './connectionForm'
import { ENGINE_TYPES } from './sourceTypes'

import ConnectionFlavorBadge from './ConnectionFlavorBadge.vue'
import ConnectionSchemeBadge from './ConnectionSchemeBadge.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Saved connection.
   */
  connection: ConnectionSummary
  /**
   * Name of the connection, as typed in the form.
   */
  name: string
  /**
   * Is the form changed, not saved yet?
   */
  changed: boolean
  /**
   * Is a test of the connection running?
   */
  probing: boolean
}>()

defineEmits<{
  /**
   * Tests the connection.
   */
  probe: []
  /**
   * Starts a new connection with its settings.
   */
  duplicate: []
  /**
   * Asks to delete the connection.
   */
  remove: []
}>()

/**
 * Databases of a source held in files, `null` for a server.
 */
const files = computed(() => filesOf(props.connection.settings))
</script>

<template>
  <div class="flex items-center gap-4 border-b border-line px-8 pt-6 pb-4">
    <span
      class="grid size-12 shrink-0 place-items-center rounded-control bg-primary/15 text-primary"
      aria-hidden="true"
    >
      <component :is="ENGINE_TYPES[connection.engine].icon" class="size-5" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-1">
      <h3 class="flex min-w-0 items-center gap-2 text-lg font-semibold text-fg-strong">
        <span class="truncate text-trim">{{ name || $t('connections.unnamed') }}</span>
        <connection-flavor-badge
          v-if="connection.probe"
          :flavor="connection.probe.flavor"
          :version="connection.probe.version"
        />
      </h3>
      <div class="flex min-w-0 items-center gap-4 text-sm text-fg-secondary">
        <span v-if="connection.probe" class="truncate font-mono">
          {{ serverName(connection.probe.flavor, connection.probe.version) }}
        </span>
        <span class="flex shrink-0 items-center gap-2">
          <span
            class="size-2 rounded-full"
            :class="
              changed ? 'bg-warning' : connection.probe !== null ? 'bg-success' : 'bg-fg-faint'
            "
            aria-hidden="true"
          />
          {{ changed ? $t('connections.card.changed') : connectedText(connection) }}
        </span>
      </div>
      <div v-if="files" class="flex min-w-0 items-center gap-2 text-sm text-fg-secondary">
        <connection-scheme-badge :scheme="files.scheme" />
        <span v-if="files.scheme !== 'memory'" class="truncate font-mono text-trim">
          {{ placeOf(connection.settings) }}
        </span>
        <span class="shrink-0 text-trim">{{ attachedText(files.attached) }}</span>
      </div>
    </div>
    <div class="flex shrink-0 items-center gap-3">
      <ui-button
        :icon="PlugZap"
        :label="$t('connections.card.test')"
        :loading="probing"
        @click="$emit('probe')"
      />
      <ui-button
        :icon="CopyPlus"
        :aria-label="$t('connections.card.duplicate')"
        v-tooltip="{
          title: $t('connections.card.duplicate'),
          description: $t('connections.card.duplicate_description'),
        }"
        @click="$emit('duplicate')"
      />
      <ui-button
        :icon="Trash2"
        tone="error"
        :aria-label="$t('connections.card.remove')"
        v-tooltip="{
          title: $t('connections.card.remove'),
          description: $t('connections.card.remove_description'),
        }"
        @click="$emit('remove')"
      />
    </div>
  </div>
</template>
