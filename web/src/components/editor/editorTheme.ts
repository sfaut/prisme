/**
 * Theme of the CodeMirror editors, light or dark like the rest of the
 * interface: the SQL editor, and the data explorer (JSON and XML).
 *
 * All the colors are CSS variables of the theme (`assets/main.css`):
 * background, text, borders and tooltips, highlights (`--editor-*`) and
 * syntax highlighting (`--sql-*`, `--data-*`). Switching from light to dark
 * changes these variables, without reconfiguring the editor.
 */

import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import type { Extension } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { tags } from '@lezer/highlight'

/**
 * Background, gutter, cursor, selection, tooltips and completion list.
 */
const chrome = EditorView.theme({
  '&': { backgroundColor: 'var(--color-surface)', color: 'var(--color-fg-strong)' },
  // No focus outline: only the text input fields have a focus ring.
  '&.cm-focused': { outline: 'none' },
  '.cm-content': { caretColor: 'var(--color-fg-strong)' },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--color-fg-strong)' },
  '.cm-gutters': {
    backgroundColor: 'var(--color-surface-sunken)',
    color: 'var(--color-fg-faint)',
    borderRight: 'var(--line-width) solid var(--color-line)',
  },
  // Line numbers as the row numbers of the grid: code font smaller than the
  // text, on the right, centered on their line, one unit on each side; room
  // for `--gutter-digits` digits at least (the digits of the code font all
  // have the width of `1ch`), more for a larger number.
  '.cm-lineNumbers .cm-gutterElement': {
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'flex-end',
    minWidth: 'calc(var(--gutter-digits) * 1ch + var(--spacing) * 3)',
    padding: '0 var(--spacing)',
    fontFamily: 'var(--font-mono)',
    fontSize: 'var(--gutter-font-size)',
  },
  '.cm-activeLine': { backgroundColor: 'var(--editor-active-line)' },
  '.cm-activeLineGutter': { backgroundColor: 'var(--editor-active-gutter)' },
  '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection':
    { backgroundColor: 'var(--editor-selection)' },
  '.cm-selectionMatch': { backgroundColor: 'var(--editor-selection-match)' },
  '&.cm-focused .cm-matchingBracket': { backgroundColor: 'var(--editor-bracket-match)' },
  '&.cm-focused .cm-nonmatchingBracket': { backgroundColor: 'var(--editor-bracket-mismatch)' },
  '.cm-tooltip': {
    backgroundColor: 'var(--color-surface-raised)',
    color: 'var(--color-fg)',
    border: 'var(--line-width) solid var(--color-line)',
    borderRadius: 'var(--radius-overlay)',
  },
  '.cm-tooltip-autocomplete > ul > li[aria-selected]': {
    backgroundColor: 'var(--color-primary)',
    color: 'var(--color-surface)',
  },
  '.cm-completionDetail': { color: 'var(--color-fg-secondary)' },
  '.cm-tooltip-autocomplete > ul > li[aria-selected] .cm-completionDetail': { color: 'inherit' },
  '.cm-panels': { backgroundColor: 'var(--color-surface-raised)', color: 'var(--color-fg)' },
  // Results of the search of the data explorer, the current one alike.
  '.cm-dataMatch, .cm-dataMatch-current': { backgroundColor: 'var(--editor-search-match)' },
  // Folded content ("…"), in place of the browser's grey.
  '.cm-foldPlaceholder': {
    backgroundColor: 'var(--color-surface-strong)',
    border: 'none',
    color: 'var(--color-fg-secondary)',
  },
})

/**
 * Syntax highlighting, after the categories of `@codemirror/lang-sql`, then
 * of `@codemirror/lang-json`, `@codemirror/lang-xml`,
 * `@codemirror/lang-html` and `@codemirror/lang-markdown`: names of the
 * members and of the elements, names of the attributes; values as in SQL.
 */
const highlight = HighlightStyle.define([
  { tag: tags.keyword, color: 'var(--sql-keyword)' },
  { tag: tags.typeName, color: 'var(--sql-type)' },
  {
    tag: [tags.string, tags.special(tags.string), tags.attributeValue],
    color: 'var(--sql-string)',
  },
  // Numbers and values: NULL, booleans, words that designate a value (CURRENT_DATE...).
  {
    tag: [tags.number, tags.bool, tags.null, tags.standard(tags.name)],
    color: 'var(--sql-number)',
  },
  { tag: tags.special(tags.name), color: 'var(--sql-variable)' },
  { tag: [tags.lineComment, tags.blockComment], color: 'var(--sql-comment)', fontStyle: 'italic' },
  { tag: [tags.operator, tags.punctuation], color: 'var(--color-fg-secondary)' },
  { tag: [tags.propertyName, tags.tagName], color: 'var(--data-name)' },
  { tag: tags.attributeName, color: 'var(--data-attribute)' },
  // Text of the cells of a notebook, in Markdown.
  { tag: tags.heading, color: 'var(--sql-keyword)', fontWeight: '600' },
  { tag: tags.strong, fontWeight: '600' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: [tags.link, tags.url, tags.monospace], color: 'var(--sql-string)' },
])

/**
 * Whole theme of the editor, to place after `basicSetup`.
 */
export function editorTheme(): Extension {
  return [chrome, syntaxHighlighting(highlight)]
}
