<!--
  SQL editor, based on CodeMirror 6.

  Highlighting according to the dialect and the version of the server (MySQL or
  MariaDB: keywords and lexical rules read from the server, see
  `sqlDialect.ts`), line numbers
  alone in their gutter, like the row numbers of the grid (`sqlSetup.ts`:
  no fold arrows, folding stays on Ctrl+Shift+[ and Ctrl+Shift+]),
  light or dark theme like the interface (`editorTheme.ts`), undo history,
  completion of names only: databases, tables, columns, functions and
  procedures (namespace built from the catalog, see `sqlCompletion.ts`).
  Keywords (SELECT, UPDATE...) are not offered, and an option must start
  with the typed text (or take its initials): no scattered matching. The
  query that Ctrl+Enter would run is highlighted (`currentStatement.ts`)
  and syntax errors are underlined, with their message on hover: the text
  is analysed by the server shortly after each keystroke. Ctrl+Enter
  (Cmd+Enter on Mac) emits `run` with the cursor position;
  Ctrl+Shift+Enter emits `run-all` with the selected passages (none: all
  the queries); `selection` tells whether text is selected, for "Exécuter
  précisément". Tab and Shift+Tab indent by stops of `indentSize` spaces (a
  setting of the user), like Backspace in the indentation and Ctrl+[ /
  Ctrl+], Enter goes to a new line at the indentation of the line it leaves
  (`editorIndent.ts`). Ctrl+Up and Ctrl+Down scroll the text by one line
  without moving the cursor (`editorScroll.ts`). The blanks at the end
  of a line go when the cursor leaves it, except inside a string
  (`editorTrim.ts`). The text binds with `v-model`, the position in it
  (selection, first line shown, folded passages) with `v-model:position`:
  the editor opens where it was left (`editorPosition.ts`). The editor view writes
  generated text through `changeText` (queries of the navigator, CTE) and
  `insertText` (`IN` clause of a selection, at the cursor).
-->
<script setup lang="ts">
import { autocompletion } from '@codemirror/autocomplete'
import { LanguageSupport, codeFolding, foldedRanges } from '@codemirror/language'
import { type Diagnostic, forEachDiagnostic, setDiagnostics } from '@codemirror/lint'
import {
  MariaSQL,
  MySQL,
  PostgreSQL,
  SQLite,
  StandardSQL,
  type SQLDialect,
  schemaCompletionSource,
} from '@codemirror/lang-sql'
import {
  type ChangeSpec,
  Compartment,
  EditorSelection,
  type TransactionSpec,
} from '@codemirror/state'
import { keymap } from '@codemirror/view'
import { EditorView } from 'codemirror'
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef, watch } from 'vue'

import { analyzeSql } from '@/api/analyze'
import type { DialectOptions } from '@/api/generated/DialectOptions'
import type { DialectSyntax } from '@/api/generated/DialectSyntax'
import type { Flavor } from '@/api/generated/Flavor'
import type { NamespaceLevel } from '@/api/generated/NamespaceLevel'
import type { SelectionRange } from '@/api/generated/SelectionRange'
import type { SqlPosition } from '@/api/generated/SqlPosition'
import { fetchDialectSyntax } from '@/api/dialectSyntax'
import { describe, flatText } from '@/api/messages'
import type { CatalogSchema } from '@/stores/catalog'

import { currentStatement, setStatements } from './currentStatement'
import { ENGINE_MARK, type EngineError, engineDiagnostics } from './engineErrors'
import {
  dedentLines,
  editorIndentation,
  indentOrInsertSpaces,
  insertNewlineKeepingIndentation,
} from './editorIndent'
import { positionOf, restoringEffects, withinText } from './editorPosition'
import { scrollKeymap } from './editorScroll'
import { editorTheme } from './editorTheme'
import { trimTrailingBlanks } from './editorTrim'
import { completionSchema } from './sqlCompletion'
import { editorDialect } from './sqlDialect'
import { editorPhrases } from './editorPhrases'
import { sqlSetup } from './sqlSetup'

const props = defineProps<{
  /**
   * Dialect of the target server, for highlighting and keywords.
   */
  flavor: Flavor
  /**
   * Version of the target server, for its keywords; `null` while unknown.
   */
  version: string | null
  /**
   * Lexical settings of the session: under `ANSI_QUOTES`, double quotes
   * delimit identifiers (highlighting, completion, analysis); under
   * `NO_BACKSLASH_ESCAPES`, the backslash escapes nothing (highlighting,
   * analysis).
   */
  dialectOptions: DialectOptions
  /**
   * Databases of the connection's catalog: their tables and columns are
   * offered by completion.
   */
  schemas: CatalogSchema[]
  /**
   * Current database: its tables complete without a prefix. `null` if none.
   */
  defaultSchema: string | null
  /**
   * Level of the namespaces of the source, which names them in the
   * completion (`base`, `schéma`).
   */
  level: NamespaceLevel
  /**
   * Does the case of the types count (`Capabilities.case_sensitive_types`)?
   * The completion then shows them as the source writes them.
   */
  typesAsWritten?: boolean
  /**
   * Gap between two tab stops, in spaces.
   */
  indentSize: number
  /**
   * Errors that the engine placed in the text, underlined.
   */
  engineErrors: EngineError[]
  /**
   * Is the text that of a cell of a notebook, which has one result? The
   * analysis then underlines each further query that returns rows.
   */
  singleResult?: boolean
  /**
   * Has the editor no border of its own, inside something framed?
   */
  frameless?: boolean
  /**
   * Name of the field, read by screen readers, when several are on screen.
   */
  label?: string
}>()

/**
 * Text of the editor.
 */
const text = defineModel<string>({ required: true })

/**
 * Position in the text: selection, first line shown, folded passages. Read
 * when the editor opens, then kept up to date.
 */
const position = defineModel<SqlPosition>('position')

const emit = defineEmits<{
  /**
   * The user asks to run the query under the cursor (Ctrl+Enter).
   */
  run: [cursor: number]
  /**
   * The user asks to run the queries the selected passages touch, or all of
   * them if nothing is selected (Ctrl+Shift+Enter).
   */
  'run-all': [selection: SelectionRange[]]
  /**
   * Text becomes selected in the editor (`true`), or no longer is (`false`).
   */
  selection: [selected: boolean]
}>()

const host = useTemplateRef<HTMLDivElement>('host')

/**
 * Slot of the language in the configuration, to change it with the dialect,
 * the catalog or the current database.
 */
const language = new Compartment()

/**
 * Slot of the indentation in the configuration, to change it with the settings.
 */
const indentation = new Compartment()

let view: EditorView | null = null

/**
 * Was text selected in the editor, at the last change of the selection?
 */
let selected = false

/**
 * Delay between the last keystroke and the analysis of the text, in milliseconds.
 */
const ANALYSIS_DELAY = 250

/**
 * Pending deferred analysis, absent if none.
 */
let analysisTimer: ReturnType<typeof setTimeout> | undefined

/**
 * Underlines the syntax errors and the errors placed by the engine
 * (`engineErrors.ts`), together, as the editor holds a single set of
 * diagnostics.
 *
 * @param syntax
 *     Syntax errors of a new analysis; `null` keeps those shown, which
 *     follow the changes of the text until the next analysis.
 * @param spec What the same transaction changes besides.
 */
function showDiagnostics(syntax: Diagnostic[] | null, spec: TransactionSpec = {}): void {
  if (view === null) {
    return
  }
  const { state } = view
  const kept: Diagnostic[] = []
  if (syntax === null) {
    forEachDiagnostic(state, (diagnostic, from, to) => {
      if (diagnostic.markClass !== ENGINE_MARK) {
        kept.push({ ...diagnostic, from, to })
      }
    })
  }
  const diagnostics = [...(syntax ?? kept), ...engineDiagnostics(state, props.engineErrors)]
  view.dispatch(setDiagnostics(state, diagnostics), spec)
}

/**
 * Schedules the analysis of the text, replacing the one that was waiting.
 */
function scheduleAnalysis(): void {
  clearTimeout(analysisTimer)
  analysisTimer = setTimeout(analyze, ANALYSIS_DELAY)
}

/**
 * Has the server analyse the text and passes the result on to the editor
 * (queries and syntax errors),
 * unless the text changed in the meantime (another analysis will follow). A
 * failure has no consequence: the editor keeps the previous analysis.
 */
async function analyze(): Promise<void> {
  const doc = view?.state.doc
  if (doc === undefined) {
    return
  }
  try {
    const analysis = await analyzeSql(
      doc.toString(),
      props.flavor,
      props.dialectOptions,
      props.singleResult,
    )
    if (view?.state.doc === doc) {
      const syntax: Diagnostic[] = analysis.errors.map((error) => ({
        from: error.start,
        to: error.end,
        severity: 'error',
        message: flatText(describe(error.detail)),
      }))
      showDiagnostics(syntax, { effects: setStatements.of(analysis.statements) })
    }
  } catch {
    // Server unreachable: the analysis will come back on the next keystroke.
  }
}

/**
 * Syntax of the server's dialect and version (keywords, lexical rules),
 * `null` as long as it is not received: highlighting then uses the dialect
 * of `lang-sql`.
 */
let syntax: DialectSyntax | null = null

/**
 * Reserved words of the server's dialect and version, in capitals: a name of
 * the catalog that is one is quoted by completion. None as long as the
 * keywords are not received.
 */
const reserved = shallowRef<ReadonlySet<string>>(new Set())

/**
 * Does a name without quotes hold letters beyond ASCII in the server's
 * dialect? Assumed so as long as its syntax is not received.
 */
const unicodeNames = shallowRef(true)

/**
 * Databases, tables and columns offered by completion, quoted when needed.
 */
const completion = computed(() =>
  completionSchema(props.schemas, {
    ansiQuotes: props.dialectOptions.ansi_quotes,
    reserved: reserved.value,
    unicodeNames: unicodeNames.value,
    level: props.level,
    typesAsWritten: props.typesAsWritten,
  }),
)

/**
 * Number of the last request of the syntax: an answer that arrives after a
 * newer request is ignored, as it may describe another dialect or version.
 */
let keywordsRequest = 0

/**
 * Reads the syntax of the server's dialect and version (keywords, lexical
 * rules), then highlights the text again. A failure keeps the highlighting
 * in place.
 */
async function loadKeywords(): Promise<void> {
  const request = ++keywordsRequest
  try {
    const received = await fetchDialectSyntax(props.flavor, props.version)
    if (request !== keywordsRequest) {
      return
    }
    syntax = received
    reserved.value = new Set(received.reserved)
    unicodeNames.value = received.lexical.unicode_names
    view?.dispatch({ effects: language.reconfigure(currentLanguage()) })
  } catch {
    // Server unreachable: lang-sql's highlighting stays in place.
  }
}

/**
 * Dialect of CodeMirror of each flavor, used as long as the syntax of the
 * server is not received.
 */
const FALLBACK_DIALECTS: Record<Flavor, SQLDialect> = {
  mysql: MySQL,
  mariadb: MariaSQL,
  postgresql: PostgreSQL,
  clickhouse: StandardSQL,
  sqlite: SQLite,
  duckdb: PostgreSQL,
}

/**
 * CodeMirror language of the editor: dialect and completion, from the
 * properties and the syntax received.
 */
function currentLanguage(): LanguageSupport {
  const fallback = FALLBACK_DIALECTS[props.flavor]
  const dialect =
    syntax === null ? fallback : editorDialect(syntax, props.flavor, props.dialectOptions)
  // Workaround: language assembled by hand, because `sql()` always adds the
  // completion of keywords; only the names of the catalog are offered
  // (`docs/guides/DEVELOPER.md`, section "Workarounds").
  const names = schemaCompletionSource({
    dialect,
    schema: completion.value,
    defaultSchema: props.defaultSchema ?? undefined,
  })
  return new LanguageSupport(dialect.language, [dialect.language.data.of({ autocomplete: names })])
}

/**
 * Gives the position of the editor to its model, if it changed.
 *
 * @param editor View of the editor.
 */
function notePosition(editor: EditorView): void {
  const next = positionOf(editor)
  if (JSON.stringify(next) !== JSON.stringify(position.value)) {
    position.value = next
  }
}

onMounted(() => {
  const start = position.value ? withinText(position.value, text.value.length) : null
  view = new EditorView({
    parent: host.value!,
    doc: text.value,
    selection: start ? EditorSelection.single(start.anchor, start.head) : undefined,
    extensions: [
      // Before sqlSetup, to take precedence over its own shortcuts.
      keymap.of([
        {
          key: 'Mod-Enter',
          run: (editor) => {
            emit('run', editor.state.selection.main.head)
            return true
          },
        },
        {
          key: 'Mod-Shift-Enter',
          run: (editor) => {
            emit('run-all', selectedPassages(editor))
            return true
          },
        },
        // Escape then Tab, or Ctrl+M, give Tab back to the browser (CodeMirror).
        { key: 'Tab', run: indentOrInsertSpaces, shift: dedentLines },
        // Indentation of the line left, without the SQL language's; completion,
        // which takes precedence, keeps Enter to accept.
        {
          key: 'Enter',
          run: insertNewlineKeepingIndentation,
          shift: insertNewlineKeepingIndentation,
        },
        ...scrollKeymap,
      ]),
      sqlSetup,
      editorPhrases(),
      indentation.of(editorIndentation(props.indentSize)),
      // Strict completion: start of the name or initials, never scattered letters.
      autocompletion({ filterStrict: true }),
      editorTheme(),
      props.label ? EditorView.contentAttributes.of({ 'aria-label': props.label }) : [],
      language.of(currentLanguage()),
      currentStatement(),
      trimTrailingBlanks(),
      codeFolding(),
      EditorView.domEventHandlers({ scroll: (_event, editor) => notePosition(editor) }),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          text.value = update.state.doc.toString()
          scheduleAnalysis()
        }
        if (
          update.docChanged ||
          update.selectionSet ||
          foldedRanges(update.startState) !== foldedRanges(update.state)
        ) {
          notePosition(update.view)
        }
        const selecting = update.state.selection.ranges.some((range) => !range.empty)
        if (selecting !== selected) {
          selected = selecting
          emit('selection', selecting)
        }
      }),
    ],
  })
  if (start) {
    view.dispatch({ effects: restoringEffects(start) })
  }
  scheduleAnalysis()
})

// Text changed from outside (and not by typing): the content is replaced.
watch(text, (value) => {
  if (view && value !== view.state.doc.toString()) {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
  }
})

watch(
  () => [props.flavor, props.dialectOptions, completion.value, props.defaultSchema],
  () => view?.dispatch({ effects: language.reconfigure(currentLanguage()) }),
)

watch(
  () => props.indentSize,
  (size) => view?.dispatch({ effects: indentation.reconfigure(editorIndentation(size)) }),
)

// The errors of the engine follow the runs and the text (`errorOffset`).
watch(
  () => props.engineErrors.map((error) => `${error.at} ${error.message}`).join('\n'),
  () => showDiagnostics(null),
)

// The dialect changes when the session opens: the analysis must be redone.
watch(() => [props.flavor, props.dialectOptions], scheduleAnalysis)

// Dialect or version known or changed: their keywords must be read again.
watch(() => [props.flavor, props.version], loadKeywords, { immediate: true })

onBeforeUnmount(() => {
  clearTimeout(analysisTimer)
  view?.destroy()
  view = null
})

/**
 * Passages selected in the editor, in UTF-16 units; the cursors without a
 * selection are left out.
 *
 * @param editor View of the editor.
 */
function selectedPassages(editor: EditorView): SelectionRange[] {
  return editor.state.selection.ranges
    .filter((range) => !range.empty)
    .map((range) => ({ start: range.from, end: range.to }))
}

/**
 * Position of the cursor in the text, in UTF-16 units (0 before mounting).
 */
function cursor(): number {
  return view?.state.selection.main.head ?? 0
}

/**
 * Passages selected in the editor, for the "Exécuter tout" and "Exécuter
 * précisément" buttons: the same as Ctrl+Shift+Enter. None before mounting.
 */
function selection(): SelectionRange[] {
  return view ? selectedPassages(view) : []
}

/**
 * Changes the text of the editor (a query generated by the navigator), then
 * gives the focus to the editor, cursor at the given place, scrolled into
 * view, ready to edit. Ctrl+Z undoes the change. No effect before mounting.
 *
 * @param changes Changes, in positions of the current text.
 * @param cursor Position of the cursor in the changed text, in UTF-16 units.
 */
function changeText(changes: ChangeSpec, cursor: number): void {
  if (!view) {
    return
  }
  view.dispatch({ changes, selection: { anchor: cursor }, scrollIntoView: true })
  view.focus()
}

/**
 * Writes a text in place of each selected passage, or at the cursor, then
 * gives the focus to the editor, the cursor after the text, scrolled into
 * view. Ctrl+Z undoes it. No effect before mounting.
 *
 * @param text Text written.
 */
function insertText(text: string): void {
  if (!view) {
    return
  }
  view.dispatch(view.state.replaceSelection(text), { scrollIntoView: true })
  view.focus()
}

/**
 * Gives the focus to the editor. No effect before mounting.
 */
function focus(): void {
  view?.focus()
}

defineExpose({ cursor, selection, changeText, insertText, focus })
</script>

<template>
  <div ref="host" class="sql-editor" :class="{ framed: !frameless }" />
</template>

<style scoped>
.sql-editor {
  block-size: 100%;
}

.framed {
  border: var(--line-width) solid var(--color-line);
  border-radius: var(--radius-control);
  overflow: hidden;
}

.sql-editor :deep(.cm-editor) {
  block-size: 100%;
  font-size: var(--editor-font-size);
}

.sql-editor :deep(.cm-scroller) {
  font-family: var(--font-mono);
}
</style>
