/**
 * Texts of CodeMirror's own panels (search, go to line, completion), in the language of the
 * interface: CodeMirror looks each of its English phrases up in `EditorState.phrases`.
 */
import { EditorState, type Extension } from '@codemirror/state'

import { i18n } from '@/i18n'

/**
 * Phrases of CodeMirror translated into the language shown, to place among the extensions of an
 * editor. Read when the editor is created.
 */
export function editorPhrases(): Extension {
  const { t } = i18n.global
  return EditorState.phrases.of({
    Find: t('codemirror.find'),
    Replace: t('codemirror.replace'),
    next: t('codemirror.next'),
    previous: t('codemirror.previous'),
    all: t('codemirror.all'),
    'match case': t('codemirror.match_case'),
    regexp: t('codemirror.regexp'),
    'by word': t('codemirror.by_word'),
    replace: t('codemirror.replace_one'),
    'replace all': t('codemirror.replace_all'),
    close: t('codemirror.close'),
    'current match': t('codemirror.current_match'),
    'on line': t('codemirror.on_line'),
    'Go to line': t('codemirror.go_to_line'),
    go: t('codemirror.go'),
    'replaced match on line $': t('codemirror.replaced_match'),
    'replaced $ matches': t('codemirror.replaced_matches'),
    Completions: t('codemirror.completions'),
  })
}
