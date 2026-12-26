import { CompletionContext, type CompletionResult } from '@codemirror/autocomplete'
import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { describe, expect, it } from 'vitest'

import { alertCompletion } from '../alertCompletion'

/**
 * Editor of a text, whose pointer is at the `|`.
 *
 * @param text Text with its pointer.
 */
function editor(text: string): EditorView {
  const anchor = text.indexOf('|')
  return new EditorView({
    state: EditorState.create({
      doc: text.replace('|', ''),
      selection: { anchor },
      extensions: [markdown({ base: markdownLanguage })],
    }),
  })
}

/**
 * Alerts offered in an editor.
 *
 * @param view Editor.
 */
function offered(view: EditorView): CompletionResult | null {
  const context = new CompletionContext(view.state, view.state.selection.main.head, false)
  return alertCompletion(context) as CompletionResult | null
}

/**
 * Text after the choice of the third alert, with its pointer.
 *
 * @param text Text with its pointer.
 */
function chosen(text: string): string {
  const view = editor(text)
  const { options, from } = offered(view)!
  const { apply } = options[2]!
  ;(apply as (...args: unknown[]) => void)(view, options[2], from, view.state.selection.main.head)
  const { doc, selection } = view.state
  return `${doc.sliceString(0, selection.main.head)}|${doc.sliceString(selection.main.head)}`
}

describe('alertCompletion', () => {
  it('offers the five alerts, with their title in the language of the interface', () => {
    expect(offered(editor('[!|]'))!.options.map(({ label, detail }) => [label, detail])).toEqual([
      ['NOTE', 'Note'],
      ['TIP', 'Conseil'],
      ['IMPORTANT', 'Important'],
      ['WARNING', 'Avertissement'],
      ['CAUTION', 'Attention'],
    ])
  })

  it('writes the whole marker, then a quoted line', () => {
    expect(chosen('Texte\n\n[!|]\n\nSuite')).toBe('Texte\n\n> [!IMPORTANT]\n> |\n\nSuite')
    expect(chosen('> [!im|]')).toBe('> [!IMPORTANT]\n> |')
    expect(chosen('> [!|\n> Texte')).toBe('> [!IMPORTANT]|\n> Texte')
  })

  it('offers nothing where GitHub reads no alert', () => {
    for (const text of [
      'a [!|]',
      '[!|] a',
      '> Texte\n> [!|]',
      '```\n[!|]\n```',
      '[|]',
      '> > [!|]',
    ]) {
      expect(offered(editor(text))).toBeNull()
    }
  })
})
