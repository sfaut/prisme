<!--
  Editor of a text cell, on CodeMirror 6: Markdown or HTML, with the gutter,
  the theme and the indentation of the SQL editor. Its height is that of its
  lines: it never scrolls. In Markdown, `[!` offers the alerts
  (`alertCompletion.ts`). Ctrl+Enter (Cmd+Enter on Mac) emits `run`. The
  text binds with `v-model`.
-->
<script setup lang="ts">
import { html } from '@codemirror/lang-html'
import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { EditorView, keymap } from '@codemirror/view'
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

import type { CellKind } from '@/api/generated/CellKind'
import {
  dedentLines,
  editorIndentation,
  indentOrInsertSpaces,
} from '@/components/editor/editorIndent'
import { editorPhrases } from '@/components/editor/editorPhrases'
import { editorTheme } from '@/components/editor/editorTheme'
import { sqlSetup } from '@/components/editor/sqlSetup'

import { alertCompletion } from './alertCompletion'

const props = defineProps<{
  /**
   * What the text is: Markdown or HTML.
   */
  kind: CellKind
  /**
   * Name of the field, read by screen readers.
   */
  label: string
  /**
   * Gap between two tab stops, in spaces.
   */
  indentSize: number
}>()

/**
 * Text of the cell.
 */
const text = defineModel<string>({ required: true })

const emit = defineEmits<{
  /**
   * The user shows the rendering (Ctrl+Enter).
   */
  run: []
}>()

const host = useTemplateRef<HTMLElement>('host')

let view: EditorView | null = null

onMounted(() => {
  view = new EditorView({
    parent: host.value!,
    doc: text.value,
    extensions: [
      // Before the setup, to take precedence over its own shortcuts.
      keymap.of([
        {
          key: 'Mod-Enter',
          run: () => {
            emit('run')
            return true
          },
        },
        { key: 'Tab', run: indentOrInsertSpaces, shift: dedentLines },
      ]),
      sqlSetup,
      editorPhrases(),
      editorIndentation(props.indentSize),
      EditorView.lineWrapping,
      EditorView.contentAttributes.of({ 'aria-label': props.label }),
      editorTheme(),
      // The alerts alone are completed in Markdown, not its HTML tags.
      props.kind === 'markdown'
        ? [
            markdown({ base: markdownLanguage, completeHTMLTags: false }),
            markdownLanguage.data.of({ autocomplete: alertCompletion }),
          ]
        : html(),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          text.value = update.state.doc.toString()
        }
      }),
    ],
  })
})

// Text changed from outside (and not by typing): the content is replaced.
watch(text, (value) => {
  if (view && value !== view.state.doc.toString()) {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
  }
})

onBeforeUnmount(() => {
  view?.destroy()
  view = null
})

/**
 * Gives the focus to the editor.
 */
function focus(): void {
  view?.focus()
}

defineExpose({ focus })
</script>

<template>
  <div ref="host" class="text-editor" />
</template>

<style scoped>
/* Its corner follows that of the cell it fills. */
.text-editor :deep(.cm-editor) {
  block-size: 100%;
  border-end-end-radius: var(--radius-control);
  font-size: var(--editor-font-size);
}

.text-editor :deep(.cm-scroller) {
  font-family: var(--font-mono);
}
</style>
