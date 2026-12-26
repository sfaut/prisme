<!--
  Where a SQL cell runs, in its header: the results of the notebook, which it
  reads by the names of the cells, or a connection, followed by the badge of
  its engine, in the list too, then the database or the schema of the run once its catalog is
  read. "Par défaut" leaves those of the connection.

  Folded, the cell only tells its source: the same name and badge, at the place
  they have in the list, whose border and padding are kept.
-->
<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { CellSource } from '@/api/generated/CellSource'
import type { Namespace } from '@/api/generated/Namespace'
import type { NotebookSource } from '@/api/querySession'
import { innerLevel, levelNames } from '@/api/namespaceLevels'
import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { useCatalogStore } from '@/stores/catalog'
import { useConnectionsStore } from '@/stores/connections'

defineProps<{
  /**
   * Is the cell folded?
   */
  folded: boolean
}>()

/**
 * Source of the cell.
 */
const source = defineModel<CellSource>({ required: true })

const { t } = useI18n()
const connections = useConnectionsStore()
const catalog = useCatalogStore()

/**
 * Connection of the cell, absent as long as none is chosen.
 */
const connection = computed(() => {
  const id = source.value.kind === 'connection' ? source.value.connection_id : null
  return connections.connections.find((candidate) => candidate.id === id)
})

/**
 * Sources offered: the notebook, then the connections, by name.
 */
const choices = computed<{ value: NotebookSource; label: string }[]>(() => [
  { value: 'results', label: t('notebook.source.notebook') },
  ...connections.connections.map(({ id, name }) => ({ value: id, label: name })),
])

/**
 * Source chosen, absent as long as there is none.
 */
const chosen = computed<NotebookSource | undefined>(() =>
  source.value.kind === 'notebook' ? 'results' : connection.value?.id,
)

/**
 * Name of the source chosen, absent as long as there is none.
 */
const chosenLabel = computed(
  () => choices.value.find((choice) => choice.value === chosen.value)?.label,
)

/**
 * Engine of a source, as last detected: none for the notebook, nor for a
 * connection never opened.
 *
 * @param value Source.
 */
function probeOf(value: NotebookSource | undefined) {
  return connections.connections.find((candidate) => candidate.id === value)?.probe
}

/**
 * Database and schema of the run, none for those of the connection.
 */
const namespace = computed<Namespace>(() =>
  source.value.kind === 'connection' ? source.value.namespace : [],
)

/**
 * Databases or schemas offered: those of the catalog read, and that of the
 * cell. Each value is the path written in JSON, as a name can hold any
 * character; an empty path stands for that of the connection.
 */
const namespaces = computed(() => {
  const read = connection.value ? (catalog.catalogOf(connection.value.id)?.schemas ?? []) : []
  const paths = read.filter((schema) => !schema.system).map((schema) => schema.namespace)
  if (
    namespace.value.length > 0 &&
    !paths.some((path) => String(path) === String(namespace.value))
  ) {
    paths.push(namespace.value)
  }
  return [
    { value: JSON.stringify([]), label: t('notebook.source.default') },
    ...paths.map((path) => ({ value: JSON.stringify(path), label: path.join('.') })),
  ]
})

/**
 * Name of the level chosen: "base", "schéma".
 */
const level = computed(() => levelNames(innerLevel(connection.value?.capabilities)).name)

/**
 * Runs the cell elsewhere: on the results of the notebook, or on a connection,
 * in its own database and schema.
 *
 * @param value Source chosen.
 */
function chooseSource(value: NotebookSource | undefined): void {
  if (value === 'results') {
    source.value = { kind: 'notebook' }
  } else if (value !== undefined && value !== connection.value?.id) {
    source.value = { kind: 'connection', connection_id: value, namespace: [] }
  }
}

/**
 * Runs the cell in another database or schema of its connection.
 *
 * @param path Path chosen, in JSON.
 */
function chooseNamespace(path: string | undefined): void {
  if (path !== undefined && connection.value) {
    source.value = {
      kind: 'connection',
      connection_id: connection.value.id,
      namespace: JSON.parse(path) as Namespace,
    }
  }
}
</script>

<template>
  <span
    v-if="folded"
    class="flex min-w-0 items-center gap-3 border border-transparent px-3"
    :class="chosenLabel ? 'text-fg-strong' : 'text-fg-faint'"
  >
    <span class="text-trim">{{ chosenLabel ?? $t('notebook.source.choose') }}</span>
    <connection-flavor-badge
      v-if="probeOf(chosen)"
      :flavor="probeOf(chosen)!.flavor"
      :version="probeOf(chosen)!.version"
    />
  </span>
  <span v-else class="flex min-w-0 items-center gap-2">
    <ui-select
      :model-value="chosen"
      :items="choices"
      :label="$t('notebook.source.connection')"
      :placeholder="$t('notebook.source.choose')"
      class="min-w-0"
      @update:model-value="chooseSource"
    >
      <template #after="{ value }">
        <connection-flavor-badge
          v-if="probeOf(value)"
          :flavor="probeOf(value)!.flavor"
          :version="probeOf(value)!.version"
        />
      </template>
    </ui-select>
    <ui-select
      v-if="connection && namespaces.length > 1"
      :model-value="JSON.stringify(namespace)"
      :items="namespaces"
      :label="level"
      class="min-w-0"
      @update:model-value="chooseNamespace"
    />
  </span>
</template>
