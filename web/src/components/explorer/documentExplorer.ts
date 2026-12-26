/**
 * Data explorer of the document that holds a component, given by the view of
 * the document (`EditorView`) to the components under it: the result grid
 * publishes its selection to the explorer of its own document
 * (`stores/explorer.ts`), without the components in between carrying it.
 */
import { type InjectionKey, inject } from 'vue'

/**
 * Data explorer of a document.
 */
export interface DocumentExplorer {
  /**
   * Id of the document: an editor and a notebook never share one.
   */
  documentId: number
  /**
   * Is the explorer open? Closed, the grids publish nothing.
   */
  open: () => boolean
  /**
   * What the grid belongs to, named by the explorer: the cell of a notebook;
   * absent in an editor, which shows one grid.
   */
  source?: () => string
}

/**
 * Key of the explorer among the values given by the view.
 */
export const DOCUMENT_EXPLORER: InjectionKey<DocumentExplorer> = Symbol('document explorer')

/**
 * Explorer of the document that holds the calling component; a closed one
 * outside a document (a component mounted alone, in a test).
 */
export function injectDocumentExplorer(): DocumentExplorer {
  return inject(DOCUMENT_EXPLORER, { documentId: 0, open: () => false })
}
