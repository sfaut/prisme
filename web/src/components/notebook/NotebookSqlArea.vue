<!--
  SQL of a cell: the SQL editor of Prisme, without a frame of its own, and
  the line under it that sets its height. Its height is that of its text,
  from 4 lines to the number of the preferences, beyond which it scrolls;
  one set by hand is kept (`docs/roadmaps/NOTEBOOK.md`, decision 37). As
  long as no session is open, the dialect is that of the connection, as last
  detected.
-->
<script setup lang="ts">
import { computed, useTemplateRef } from 'vue'

import type { DialectOptions } from '@/api/generated/DialectOptions'
import type { Flavor } from '@/api/generated/Flavor'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import { innerLevel } from '@/api/namespaceLevels'
import { DEFAULT_INDENT_SIZE } from '@/components/editor/editorIndent'
import SqlEditor from '@/components/editor/SqlEditor.vue'
import { useCatalogStore } from '@/stores/catalog'
import { useConnectionsStore } from '@/stores/connections'
import { cellDisplay, useNotebookCellsStore } from '@/stores/notebookCells'
import { useSettingsStore } from '@/stores/settings'
import { cssPixels } from '@/utils/cssLength'

import NotebookResizeLine from './NotebookResizeLine.vue'

/**
 * Smallest height set by hand, in CSS pixels, read once from the theme.
 */
const MIN_HEIGHT = cssPixels('--notebook-sql-min-height', 36)

const props = defineProps<{
  /**
   * SQL cell.
   */
  cell: NotebookCell
}>()

const emit = defineEmits<{
  /**
   * The user runs the cell (Ctrl+Enter, Ctrl+Shift+Enter).
   */
  run: []
}>()

const cells = useNotebookCellsStore()
const catalog = useCatalogStore()
const connections = useConnectionsStore()
const settings = useSettingsStore()

const editor = useTemplateRef<InstanceType<typeof SqlEditor>>('editor')
const area = useTemplateRef<HTMLElement>('area')

/**
 * Connection of the cell, absent as long as none is chosen.
 */
const connection = computed(() => {
  const source = props.cell.source
  const id = source?.kind === 'connection' ? source.connection_id : null
  return connections.connections.find((candidate) => candidate.id === id)
})

/**
 * Lexical settings of the source before its session: those of a session
 * without modes for MySQL and MariaDB, those of the other engines, always
 * the same.
 *
 * @param flavor Engine of the source.
 */
function dialectOptions(flavor: Flavor): DialectOptions {
  const lineage = flavor === 'mysql' || flavor === 'mariadb'
  return { ansi_quotes: !lineage, no_backslash_escapes: !lineage && flavor !== 'clickhouse' }
}

/**
 * Properties of the SQL editor that the source gives.
 */
const editorProps = computed(() => {
  const flavor = connection.value?.probe?.flavor ?? 'mysql'
  const read = connection.value && catalog.catalogOf(connection.value.id)
  const source = props.cell.source
  const namespace = source?.kind === 'connection' ? source.namespace : []
  return {
    flavor,
    version: connection.value?.probe?.version ?? null,
    dialectOptions: dialectOptions(flavor),
    schemas: read?.schemas ?? [],
    level: innerLevel(connection.value?.capabilities),
    typesAsWritten: connection.value?.capabilities.case_sensitive_types,
    defaultSchema: namespace.at(-1) ?? null,
    indentSize: settings.settings?.indent_size ?? DEFAULT_INDENT_SIZE,
    engineErrors: [],
  }
})

/**
 * Height set by hand, in CSS pixels; `null`: that of the text.
 */
const height = computed(() => cellDisplay(props.cell).sql_height)

defineExpose({
  /**
   * Gives the focus to the editor.
   */
  focus: () => editor.value?.focus(),
})
</script>

<template>
  <div
    ref="area"
    class="sql-area"
    :data-auto="height === null || undefined"
    :style="height === null ? { '--lines': settings.notebook.sqlLines } : { height: `${height}px` }"
  >
    <sql-editor
      ref="editor"
      :model-value="cell.text"
      v-bind="editorProps"
      single-result
      frameless
      :label="$t('notebook.cell.sql', { name: cell.name })"
      @update:model-value="(text) => cells.setText(cell, text)"
      @run="emit('run')"
      @run-all="emit('run')"
    />
  </div>
  <notebook-resize-line
    :label="$t('notebook.cell.sql_height', { name: cell.name })"
    :target="area"
    :min="MIN_HEIGHT"
    @resize="(height) => cells.changeDisplay(cell, { sql_height: height })"
  />
</template>

<style scoped>
@reference "@/assets/main.css";

/* Automatic height: whole lines (`lh`), and the padding of the text. */
.sql-area[data-auto] :deep(.cm-scroller) {
  min-block-size: calc(4lh + --spacing(3));
  max-block-size: calc(var(--lines) * 1lh + --spacing(3));
}
</style>
