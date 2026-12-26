<!--
  Body of a text cell, by its display (`docs/roadmaps/NOTEBOOK.md`, decision
  17): its code, its code beside its preview, which follows the typing, or
  its rendering alone, aligned with the text of the editors.
-->
<script setup lang="ts">
import { computed, useTemplateRef } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { DEFAULT_INDENT_SIZE } from '@/components/editor/editorIndent'
import { cellDisplay, useNotebookCellsStore } from '@/stores/notebookCells'
import { useSettingsStore } from '@/stores/settings'

import NotebookCellRendering from './NotebookCellRendering.vue'
import NotebookTextEditor from './NotebookTextEditor.vue'

const props = defineProps<{
  /**
   * Text cell.
   */
  cell: NotebookCell
}>()

const emit = defineEmits<{
  /**
   * The user shows the rendering (Ctrl+Enter).
   */
  run: []
}>()

const cells = useNotebookCellsStore()
const settings = useSettingsStore()

const editor = useTemplateRef<InstanceType<typeof NotebookTextEditor>>('editor')

/**
 * What the cell shows.
 */
const view = computed(() => cellDisplay(props.cell).view)

defineExpose({
  /**
   * Gives the focus to the editor, if it is shown.
   */
  focus: () => editor.value?.focus(),
})
</script>

<template>
  <div class="flex border-t border-line">
    <notebook-text-editor
      v-if="view !== 'result'"
      ref="editor"
      class="min-w-0 flex-1 basis-0"
      :kind="cell.kind"
      :label="$t('notebook.cell.text', { name: cell.name })"
      :indent-size="settings.settings?.indent_size ?? DEFAULT_INDENT_SIZE"
      :model-value="cell.text"
      @update:model-value="(text) => cells.setText(cell, text)"
      @run="emit('run')"
    />
    <div
      v-if="view !== 'code'"
      class="flex min-w-0 flex-1 basis-0"
      :class="view === 'both' ? 'border-s border-line p-3' : 'rendering-alone py-3 pe-3'"
    >
      <notebook-cell-rendering class="flex-1 font-sans" :kind="cell.kind" :text="cell.text" />
    </div>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

/* The rendering starts where the text of an editor does: after the gutter,
   whose width is in digits of its own font (`editorTheme.ts`). */
.rendering-alone {
  padding-inline-start: calc(var(--gutter-digits) * 1ch + --spacing(5));
  font-family: var(--font-mono);
  font-size: var(--gutter-font-size);
}
</style>
