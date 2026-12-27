/**
 * Links between the cells of a notebook (`docs/roadmaps/NOTEBOOK.md`,
 * decisions 25 to 27): what each cell reads, as the server finds it in the
 * texts it keeps; why a result is out of date; the order that runs a cell
 * after those it reads.
 */

import { computed, ref, watch } from 'vue'
import type { ComposerTranslation } from 'vue-i18n'

import type { CellLinks } from '@/api/generated/CellLinks'
import type { CellRun } from '@/api/generated/CellRun'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import type { Namespace } from '@/api/generated/Namespace'
import { listLinks } from '@/api/notebooks'
import { useNotebookCellsStore } from '@/stores/notebookCells'

import { drawnCell, ranCell } from './chartSource'
import type { CellState } from './notebookRuns'

/**
 * Why the result of a cell is out of date: a cell it read ran again, its
 * text, its connection, or its database or schema changed; for a chart, the
 * result it draws is out of date.
 */
export type Outdated =
  | { kind: 'read'; name: string }
  | { kind: 'drawn'; name: string }
  | { kind: 'text' }
  | { kind: 'source' }
  | { kind: 'namespace' }

/**
 * State of a cell as the notebook shows it: that of its last run, or a result
 * out of date.
 */
export type ShownState = CellState | 'outdated'

/**
 * Why the result of a run is out of date, `null` when it is not.
 *
 * @param cell Cell of the run.
 * @param run Run whose result the cell keeps.
 * @param cells Cells of the notebook.
 * @param keptRun Run whose result a cell keeps, by the id of the cell.
 */
export function outdated(
  cell: NotebookCell,
  run: CellRun,
  cells: NotebookCell[],
  keptRun: (cellId: number) => CellRun | null,
): Outdated | null {
  if (cell.text !== run.text) {
    return { kind: 'text' }
  }
  const onNotebook = cell.source?.kind === 'notebook'
  const connectionId = cell.source?.kind === 'connection' ? cell.source.connection_id : null
  if (onNotebook !== run.on_notebook || connectionId !== run.connection_id) {
    return { kind: 'source' }
  }
  const chosen: Namespace = cell.source?.kind === 'connection' ? cell.source.namespace : []
  if (JSON.stringify(chosen) !== JSON.stringify(run.chosen)) {
    return { kind: 'namespace' }
  }
  for (const read of run.reads) {
    const now = keptRun(read.cell_id)
    const name = cells.find((other) => other.id === read.cell_id)?.name
    if (name !== undefined && now !== null && now.id !== read.run_id) {
      return { kind: 'read', name }
    }
  }
  return null
}

/**
 * Sentence that says why a result is out of date.
 *
 * @param reason Why it is.
 * @param t Translation of the interface.
 */
export function outdatedReason(reason: Outdated, t: ComposerTranslation): string {
  switch (reason.kind) {
    case 'read':
      return t('notebook.outdated.read', { name: reason.name })
    case 'drawn':
      return t('notebook.outdated.drawn', { name: reason.name })
    case 'text':
      return t('notebook.outdated.text')
    case 'source':
      return t('notebook.outdated.source')
    default:
      return t('notebook.outdated.namespace')
  }
}

/**
 * Puts cells after those they read, in the order of the notebook otherwise.
 * The cells of a cycle, which the server refuses, keep their order.
 *
 * @param ids Cells, in the order of the notebook.
 * @param reads What each cell reads.
 */
export function readingOrder(ids: number[], reads: (id: number) => number[]): number[] {
  const order: number[] = []
  const seen = new Set<number>()
  const visit = (id: number): void => {
    if (seen.has(id) || !ids.includes(id)) {
      return
    }
    seen.add(id)
    reads(id).forEach(visit)
    order.push(id)
  }
  ids.forEach(visit)
  return order
}

/**
 * Links between the cells of a notebook, for the component that shows it.
 *
 * @param notebookId Id of the notebook.
 * @param cells Cells of the notebook.
 * @param resultOf State of a cell, and the run whose result it keeps.
 */
export function useCellLinks(
  notebookId: number,
  cells: () => NotebookCell[],
  resultOf: (cellId: number) => { state: CellState; run: CellRun | null },
) {
  const store = useNotebookCellsStore()

  const links = ref<CellLinks[]>([])

  /**
   * Number of readings asked: only the answer of the last one counts.
   */
  let asked = 0

  /**
   * Reads the links again. A failure leaves them as they were: the server
   * checks them itself before a run.
   *
   * @returns The links, `null` after a failure.
   */
  async function read(): Promise<CellLinks[] | null> {
    const order = ++asked
    try {
      const received = await listLinks(notebookId)
      if (order === asked) {
        links.value = received
      }
      return received
    } catch {
      return null
    }
  }

  watch(
    () => store.saved[notebookId],
    () => void read(),
    { immediate: true },
  )

  /**
   * Cells by id.
   */
  const byId = computed(() => new Map(cells().map((cell) => [cell.id, cell])))

  /**
   * Cells read by a cell.
   *
   * @param cellId Id of the cell.
   */
  function reads(cellId: number): NotebookCell[] {
    const ids = links.value.find((link) => link.cell_id === cellId)?.reads ?? []
    return ids.map((id) => byId.value.get(id)).filter((cell) => cell !== undefined)
  }

  /**
   * Cells that read a cell, itself left out.
   *
   * @param cellId Id of the cell.
   */
  function readers(cellId: number): NotebookCell[] {
    return links.value
      .filter((link) => link.cell_id !== cellId && link.reads.includes(cellId))
      .map((link) => byId.value.get(link.cell_id))
      .filter((cell) => cell !== undefined)
  }

  /**
   * Why the result of a cell that succeeded is out of date, `null` when it is
   * not, or when its state says more.
   *
   * @param cell Cell.
   */
  function outdatedOf(cell: NotebookCell): Outdated | null {
    if (cell.kind === 'chart') {
      const drawn = drawnCell(cell, cells())
      return drawn !== null && outdatedOf(drawn) !== null
        ? { kind: 'drawn', name: drawn.name }
        : null
    }
    const { state, run } = resultOf(cell.id)
    return state === 'success' && run !== null
      ? outdated(cell, run, cells(), (id) => resultOf(id).run)
      : null
  }

  /**
   * State of a cell as the notebook shows it; that of the cell drawn for a
   * chart.
   *
   * @param cell Cell.
   */
  function stateOf(cell: NotebookCell): ShownState {
    const ran = ranCell(cell, cells())
    if (ran === null) {
      return 'never'
    }
    return outdatedOf(cell) === null ? resultOf(ran.id).state : 'outdated'
  }

  return { read, reads, readers, outdatedOf, stateOf }
}

/**
 * Links of a notebook, as its components receive them.
 */
export type NotebookLinks = ReturnType<typeof useCellLinks>
