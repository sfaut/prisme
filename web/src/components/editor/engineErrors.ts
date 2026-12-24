/**
 * Errors that the engine placed in the text of the editor
 * (`docs/roadmaps/POSTGRESQL.md`, decision 49): each one underlines the word
 * that starts at its place, as a syntax error found by the analysis, with
 * the message of the engine when the pointer rests on it.
 */

import type { Diagnostic } from '@codemirror/lint'
import type { EditorState } from '@codemirror/state'

/**
 * Class of the marks of the engine's errors, which tells them from the
 * syntax errors of the analysis (the source of a diagnostic would show in
 * its tooltip).
 */
export const ENGINE_MARK = 'cm-engine-error'

/**
 * Error placed by the engine in the text of the editor.
 */
export interface EngineError {
  /**
   * Place of the error in the text, in UTF-16 units.
   */
  at: number
  /**
   * Message of the engine.
   */
  message: string
}

/**
 * Diagnostics of the errors of the engine: the word that starts at the place
 * of each one, or its character alone when no word starts there (a quote, a
 * parenthesis).
 *
 * @param state State of the editor.
 * @param errors Errors of the engine.
 */
export function engineDiagnostics(state: EditorState, errors: EngineError[]): Diagnostic[] {
  const length = state.doc.length
  return errors
    .filter((error) => error.at < length)
    .map((error) => {
      const word = state.wordAt(error.at)
      const to = word !== null && word.from === error.at ? word.to : error.at + 1
      return {
        from: error.at,
        to,
        severity: 'error',
        message: error.message,
        markClass: ENGINE_MARK,
      }
    })
}
