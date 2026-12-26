/**
 * Completion of the alerts of GitHub in a Markdown cell
 * (`docs/roadmaps/NOTEBOOK.md`, decision 45): `[!` offers the five kinds, with
 * their title in the language of the interface. The one chosen writes the
 * whole marker (`> [!NOTE]`), then a quoted line, ready for the text.
 */

import {
  type Completion,
  type CompletionContext,
  type CompletionResult,
  ifNotIn,
} from '@codemirror/autocomplete'
import type { EditorView } from '@codemirror/view'

import { ALERTS } from './markdown'

/**
 * Start of a marker, alone on its line: GitHub reads none elsewhere, nor in a
 * nested quote.
 */
const MARKER = /^ {0,3}(?:> ?)?\[!(\w*)$/

/**
 * What can follow the pointer: the bracket that the editor closed itself.
 */
const CLOSING = /^\]?\s*$/

/**
 * Writes an alert in place of its line.
 *
 * @param view Editor.
 * @param completion Alert chosen, whose label is its kind.
 */
function write(view: EditorView, { label }: Completion): void {
  const { doc, selection } = view.state
  const line = doc.lineAt(selection.main.head)
  // The text of the alert may be there already, under its marker.
  const quoted = line.number < doc.lines && doc.line(line.number + 1).text.startsWith('>')
  const insert = `> [!${label}]${quoted ? '' : '\n> '}`
  view.dispatch({
    changes: { from: line.from, to: line.to, insert },
    selection: { anchor: line.from + insert.length },
    userEvent: 'input.complete',
  })
}

/**
 * Alerts offered at the pointer, `null` where none can start: in the middle
 * of a quote, whose first line alone takes a marker, or after a text.
 *
 * @param context Place of the pointer.
 */
function alerts({ state, pos }: CompletionContext): CompletionResult | null {
  const line = state.doc.lineAt(pos)
  const typed = MARKER.exec(state.sliceDoc(line.from, pos))
  const quoted = line.number > 1 && /^ {0,3}>/.test(state.doc.line(line.number - 1).text)
  if (typed === null || quoted || !CLOSING.test(state.sliceDoc(pos, line.to))) {
    return null
  }
  return {
    from: pos - typed[1]!.length,
    options: Object.entries(ALERTS).map(([kind, { title }], index) => ({
      label: kind.toUpperCase(),
      detail: title(),
      apply: write,
      // In the order of GitHub, from the least to the most serious.
      boost: -index,
    })),
    validFor: /^\w*$/,
  }
}

/**
 * Source of completion of the Markdown cells, silent in the code and the HTML.
 */
export const alertCompletion = ifNotIn(
  ['FencedCode', 'CodeBlock', 'HTMLBlock', 'CommentBlock'],
  alerts,
)
