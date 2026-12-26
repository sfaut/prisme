/**
 * Data explorers: the panels on the right of the documents (`ExplorerPanel.vue`)
 * that show the values selected in a result grid: those of a JSON or XML
 * column indented and foldable, the others as text, one paragraph per cell.
 * Each document, an editor or a notebook, has its own.
 *
 * The explorer of an editor follows its grid on screen, that of its active
 * result tab while the editor is active: this grid publishes its selection
 * here, for its document (`show`), and withdraws it when it leaves the screen
 * (`release`). While the explorer of a document is closed, its grids publish
 * nothing.
 *
 * The panel of the explorer (open or closed, its width) is part of the
 * display of its document, which tells its grids whether it is open
 * (`documentExplorer.ts`): closed by default, at the width of the theme.
 * The wrapping of long lines (`wrap`) is common to all the explorers, off by
 * default, saved with the display settings of the user (`userDisplay`
 * store).
 */

import { defineStore } from 'pinia'
import { computed, shallowReactive } from 'vue'

import type { DataCell } from '@/components/explorer/dataFormat'
import { type DataRecord, sameRecords } from '@/components/explorer/dataRecords'
import { useUserDisplayStore } from '@/stores/userDisplay'

/**
 * What the grid on screen gives the explorer.
 *
 * - `none`: nothing selected (or no grid on screen);
 * - `values`: the selected cells of a JSON or XML column, from top to bottom;
 * - `records`: any other selection, its rows from top to bottom, with the
 *   number of columns it touches.
 */
export type ExplorerContent =
  | { state: 'none' }
  | { state: 'values'; column: string; kind: 'json' | 'xml'; cells: DataCell[] }
  | { state: 'records'; columns: number; records: DataRecord[] }

/**
 * Tells whether two contents are the same, cell by cell: a grid publishes
 * again only what changed.
 *
 * @param a First content.
 * @param b Second content.
 */
export function sameContent(a: ExplorerContent, b: ExplorerContent): boolean {
  if (a.state === 'values' && b.state === 'values') {
    return (
      a.column === b.column &&
      a.kind === b.kind &&
      a.cells.length === b.cells.length &&
      a.cells.every(
        (cell, index) => cell.row === b.cells[index]!.row && cell.value === b.cells[index]!.value,
      )
    )
  }
  if (a.state === 'records' && b.state === 'records') {
    return a.columns === b.columns && sameRecords(a.records, b.records)
  }
  return a.state === 'none' && b.state === 'none'
}

/**
 * Content of an explorer without a grid that publishes.
 */
const NOTHING: ExplorerContent = { state: 'none' }

export const useExplorerStore = defineStore('explorer', () => {
  /**
   * Are long lines wrapped to the width of the panel?
   */
  const user = useUserDisplayStore()
  const wrap = computed({
    get: () => user.display.explorer.wrap,
    set: (value: boolean) => (user.display.explorer.wrap = value),
  })

  /**
   * Content published for each document by its grid on screen.
   */
  const contents = shallowReactive(new Map<number, ExplorerContent>())

  /**
   * Grid that published the content of each document.
   */
  const owners = new Map<number, symbol>()

  /**
   * Name of what the grid of each document belongs to: its cell, in a
   * notebook.
   */
  const sources = shallowReactive(new Map<number, string>())

  /**
   * Name of the cell whose values the explorer of a document shows, `''`
   * without one.
   *
   * @param documentId Id of the document.
   */
  function sourceOf(documentId: number): string {
    return contentOf(documentId).state === 'none' ? '' : (sources.get(documentId) ?? '')
  }

  /**
   * Content of a document's explorer: what its grid on screen published.
   *
   * @param documentId Id of the document.
   */
  function contentOf(documentId: number): ExplorerContent {
    return contents.get(documentId) ?? NOTHING
  }

  /**
   * Publishes the content of a grid on screen, for its document.
   *
   * @param documentId Id of the grid's document.
   * @param grid Identity of the grid.
   * @param next Its content.
   * @param source Name of what the grid belongs to, `''` for none.
   */
  function show(documentId: number, grid: symbol, next: ExplorerContent, source = ''): void {
    owners.set(documentId, grid)
    sources.set(documentId, source)
    if (!sameContent(contentOf(documentId), next)) {
      contents.set(documentId, next)
    }
  }

  /**
   * Withdraws the content of a grid that leaves the screen; no effect if
   * another grid of its document published since.
   *
   * @param documentId Id of the grid's document.
   * @param grid Identity of the grid.
   */
  function release(documentId: number, grid: symbol): void {
    if (owners.get(documentId) === grid) {
      owners.delete(documentId)
      contents.delete(documentId)
    }
  }

  /**
   * Forgets the content of the explorer of a closed document; its panel stays
   * saved with the document, which finds it again when reopened.
   *
   * @param documentId Id of the document.
   */
  function forget(documentId: number): void {
    owners.delete(documentId)
    contents.delete(documentId)
    sources.delete(documentId)
  }

  return { wrap, contentOf, sourceOf, show, release, forget }
})
