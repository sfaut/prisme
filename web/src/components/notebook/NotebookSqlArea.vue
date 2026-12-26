<!--
  SQL of a cell: the SQL editor of Prisme, without a frame of its own, and
  the line under it that sets its height. Its height is that of its text,
  from 4 lines to the number of the preferences, beyond which it scrolls;
  one set by hand is kept (`docs/roadmaps/NOTEBOOK.md`, decision 37). The
  dialect is that of the session of the cell, or, as long as none is open,
  that of its connection, as last detected (`cellServer.ts`).
-->
<script setup lang="ts">
import { computed, useTemplateRef } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { innerLevel } from '@/api/namespaceLevels'
import { errorOffset } from '@/api/querySession/selectors'
import type { QueryTab } from '@/api/querySession/state'
import { DEFAULT_INDENT_SIZE } from '@/components/editor/editorIndent'
import SqlEditor from '@/components/editor/SqlEditor.vue'
import type { ResultServer } from '@/components/result/resultExports'
import { type CatalogSchema, useCatalogStore } from '@/stores/catalog'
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
  /**
   * Server of the cell, `null` while unknown.
   */
  server: ResultServer | null
  /**
   * Results offered by the completion to a cell that reads them, `null` for a
   * cell on a connection.
   */
  results: CatalogSchema | null
  /**
   * Query of the last run that failed, whose error is underlined; `null`
   * for none.
   */
  failed: QueryTab | null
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
 * Error that the engine placed in the text, where it still is.
 */
const engineErrors = computed(() => {
  const answer = props.failed?.error?.answer?.text.split('\n')[0]
  const at = props.failed ? errorOffset(props.failed, props.cell.text) : null
  return at === null || answer === undefined ? [] : [{ at, message: answer }]
})

/**
 * Properties of the SQL editor that the source gives.
 */
const editorProps = computed(() => {
  const read = connection.value && catalog.catalogOf(connection.value.id)
  const source = props.cell.source
  const namespace = source?.kind === 'connection' ? source.namespace : []
  return {
    flavor: props.server?.flavor ?? ('mysql' as const),
    version: props.server?.version ?? null,
    dialectOptions: {
      ansi_quotes: props.server?.ansi_quotes ?? false,
      no_backslash_escapes: props.server?.no_backslash_escapes ?? false,
    },
    schemas: props.results ? [props.results] : (read?.schemas ?? []),
    level: innerLevel(connection.value?.capabilities),
    typesAsWritten: connection.value?.capabilities.case_sensitive_types,
    defaultSchema: props.results?.name ?? namespace.at(-1) ?? null,
    indentSize: settings.settings?.indent_size ?? DEFAULT_INDENT_SIZE,
    engineErrors: engineErrors.value,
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

.sql-area :deep(.cm-scroller) {
  @apply scrollbar-above-split;
}

/* Automatic height: whole lines (`lh`), and the padding of the text. */
.sql-area[data-auto] :deep(.cm-scroller) {
  min-block-size: calc(4lh + --spacing(3));
  max-block-size: calc(var(--lines) * 1lh + --spacing(3));
}
</style>
