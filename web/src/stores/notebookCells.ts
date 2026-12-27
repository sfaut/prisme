/**
 * Cells of the open notebooks: their list, their order, and for each one its
 * name, its text, its source and its display (`docs/roadmaps/NOTEBOOK.md`,
 * step 5).
 *
 * Everything is saved on the server side: the structure, the names and the
 * sources as soon as they change, the texts and the displays with a delay,
 * as those of the editors (`deferredSave`).
 */

import { defineStore } from 'pinia'
import { ref } from 'vue'

import { errorMessage } from '@/api/errorMessage'
import type { CellDisplay } from '@/api/generated/CellDisplay'
import type { CellKind } from '@/api/generated/CellKind'
import type { CellSource } from '@/api/generated/CellSource'
import type { NotebookCell } from '@/api/generated/NotebookCell'
import {
  changeCellSource,
  deleteCell,
  insertCell,
  listCells,
  renameCell,
  reorderCells,
  saveCellDisplay,
  saveCellText,
} from '@/api/notebooks'
import { NO_CHART } from '@/api/querySession/state'
import { isSameName } from '@/components/notebook/cellName'
import { notify } from '@/components/ui/toasts'
import { i18n } from '@/i18n'
import { useSettingsStore } from '@/stores/settings'
import { deferredSave } from '@/utils/deferredSave'

/**
 * Display of a cell whose display was never changed: its text, and its
 * result or its preview.
 */
const DEFAULT_DISPLAY: CellDisplay = {
  folded: false,
  view: 'both',
  sql_height: null,
  grid_height: null,
  grid: null,
  chart: NO_CHART,
}

/**
 * Display of a cell: the saved one, or the default one.
 *
 * @param cell Cell.
 */
export function cellDisplay(cell: NotebookCell): CellDisplay {
  return cell.display ?? DEFAULT_DISPLAY
}

/**
 * Does a SQL cell show its result? A folded cell and one that shows its SQL
 * alone hold no row.
 *
 * @param cell Cell.
 */
export function showsResult(cell: NotebookCell): boolean {
  const { folded, view } = cellDisplay(cell)
  return !folded && view !== 'code'
}

/**
 * Default name of a cell, in the language of the interface.
 *
 * @param cell Cell.
 */
export function defaultCellName(cell: NotebookCell): string {
  return `${i18n.global.t('notebook.cell.word')}${cell.id}`
}

export const useNotebookCellsStore = defineStore('notebookCells', () => {
  const settings = useSettingsStore()

  /**
   * Cells of each notebook read so far, from the first to the last, by id of
   * the notebook.
   */
  const cells = ref<Record<number, NotebookCell[]>>({})

  /**
   * Cell `cellId` and its notebook, `null` if it is not read.
   *
   * @param cellId Id of the cell.
   */
  function locate(cellId: number): { notebookId: number; cell: NotebookCell } | null {
    for (const [notebookId, list] of Object.entries(cells.value)) {
      const cell = list.find((candidate) => candidate.id === cellId)
      if (cell) {
        return { notebookId: Number(notebookId), cell }
      }
    }
    return null
  }

  /**
   * Changes of the cells of each notebook that the server has saved, by which
   * the links between them are read again (`cellLinks.ts`).
   */
  const saved = ref<Record<number, number>>({})

  /**
   * Counts a change saved.
   *
   * @param notebookId Id of the notebook.
   */
  function countSaved(notebookId: number): void {
    saved.value[notebookId] = (saved.value[notebookId] ?? 0) + 1
  }

  const textSaves = deferredSave<number>(
    async (cellId, keepalive) => {
      const found = locate(cellId)
      if (found) {
        await saveCellText(found.notebookId, cellId, found.cell.text, { keepalive })
        countSaved(found.notebookId)
      }
    },
    () => settings.editorSaveMs,
  )

  const displaySaves = deferredSave<number>(async (cellId, keepalive) => {
    const found = locate(cellId)
    if (found?.cell.display) {
      await saveCellDisplay(found.notebookId, cellId, found.cell.display, { keepalive })
    }
  })

  /**
   * Shows the failure of a change that the server refused.
   *
   * @param failure Failure of the request.
   */
  function report(failure: unknown): void {
    notify(errorMessage(failure), 'error')
  }

  /**
   * Reads the cells of a notebook.
   *
   * @param notebookId Id of the notebook.
   */
  async function load(notebookId: number): Promise<void> {
    cells.value[notebookId] = await listCells(notebookId)
  }

  /**
   * Source of a new SQL cell: that of the SQL cell above it, none chosen
   * without one.
   *
   * @param list Cells of the notebook.
   * @param position Rank of the new cell.
   */
  function sourceAbove(list: NotebookCell[], position: number): CellSource {
    const above = list.slice(0, position).findLast((cell) => cell.source !== null)
    return above?.source ?? { kind: 'connection', connection_id: null, namespace: [] }
  }

  /**
   * Inserts an empty cell; a chart draws the nearest SQL cell above it, else
   * the first one. A failure shows as an error toast.
   *
   * @param notebookId Id of the notebook.
   * @param position Rank it takes, those after it moving down.
   * @param kind What its text is.
   * @returns The cell, `null` after a failure.
   */
  async function insert(
    notebookId: number,
    position: number,
    kind: CellKind,
  ): Promise<NotebookCell | null> {
    const list = cells.value[notebookId] ?? []
    try {
      const cell = await insertCell(notebookId, {
        kind,
        position,
        word: i18n.global.t('notebook.cell.word'),
        source: kind === 'sql' ? sourceAbove(list, position) : null,
      })
      cells.value[notebookId] = list.toSpliced(position, 0, cell)
      countSaved(notebookId)
      if (kind === 'chart') {
        // The reactive cell, which the page shows.
        const chart = cells.value[notebookId][position]!
        const isSql = (one: NotebookCell) => one.kind === 'sql'
        const nearest = list.slice(0, position).findLast(isSql) ?? list.find(isSql)
        setText(chart, nearest?.name ?? '')
      }
      return cell
    } catch (failure) {
      report(failure)
      return null
    }
  }

  /**
   * Moves a cell of a notebook. A failure shows as an error toast, and the
   * cells take back the order of the server.
   *
   * @param notebookId Id of the notebook.
   * @param from Rank of the cell.
   * @param to Rank where it is inserted, before the move.
   */
  async function move(notebookId: number, from: number, to: number): Promise<void> {
    const list = cells.value[notebookId] ?? []
    const target = to > from ? to - 1 : to
    const moved = list[from]
    if (moved === undefined || target === from) {
      return
    }
    const order = list.toSpliced(from, 1).toSpliced(target, 0, moved)
    cells.value[notebookId] = order
    try {
      await reorderCells(
        notebookId,
        order.map((cell) => cell.id),
      )
    } catch (failure) {
      report(failure)
      await load(notebookId).catch(report)
    }
  }

  /**
   * Deletes a cell. A failure shows as an error toast, and the cell stays.
   *
   * @param notebookId Id of the notebook.
   * @param cellId Id of the cell.
   */
  async function remove(notebookId: number, cellId: number): Promise<void> {
    textSaves.cancel(cellId)
    displaySaves.cancel(cellId)
    try {
      await deleteCell(notebookId, cellId)
      cells.value[notebookId] = (cells.value[notebookId] ?? []).filter((cell) => cell.id !== cellId)
      countSaved(notebookId)
    } catch (failure) {
      report(failure)
    }
  }

  /**
   * Renames a cell, which the charts that draw it follow. A refused name shows as an error toast, and the cell
   * keeps the one it had.
   *
   * @param notebookId Id of the notebook.
   * @param cell Cell.
   * @param name New name.
   */
  async function rename(notebookId: number, cell: NotebookCell, name: string): Promise<void> {
    try {
      const charts = (cells.value[notebookId] ?? []).filter(
        (chart) => chart.kind === 'chart' && isSameName(chart.text, cell.name),
      )
      cell.name = await renameCell(notebookId, cell.id, name)
      // The server gave the charts of the cell its new name.
      for (const chart of charts) {
        chart.text = cell.name
      }
      countSaved(notebookId)
    } catch (failure) {
      report(failure)
    }
  }

  /**
   * Changes the text of a cell, saved after the delay of the preferences.
   *
   * @param cell Cell.
   * @param text Whole text.
   */
  function setText(cell: NotebookCell, text: string): void {
    cell.text = text
    textSaves.schedule(cell.id)
  }

  /**
   * Changes where a SQL cell runs. A failure shows as an error toast, and
   * the cell keeps the source it had.
   *
   * @param notebookId Id of the notebook.
   * @param cell Cell.
   * @param source New source.
   */
  async function setSource(
    notebookId: number,
    cell: NotebookCell,
    source: CellSource,
  ): Promise<void> {
    const former = cell.source
    cell.source = source
    try {
      await changeCellSource(notebookId, cell.id, source)
      countSaved(notebookId)
    } catch (failure) {
      cell.source = former
      report(failure)
    }
  }

  /**
   * Changes the display of a cell, saved shortly after.
   *
   * @param cell Cell.
   * @param change What changes in it.
   */
  function changeDisplay(cell: NotebookCell, change: Partial<CellDisplay>): void {
    cell.display = { ...cellDisplay(cell), ...change }
    displaySaves.schedule(cell.id)
  }

  /**
   * Saves at once the changes of the cells of a notebook that still wait.
   *
   * @param notebookId Id of the notebook.
   */
  async function flush(notebookId: number): Promise<void> {
    await Promise.all(
      (cells.value[notebookId] ?? []).flatMap((cell) => [
        textSaves.flush(cell.id),
        displaySaves.flush(cell.id),
      ]),
    )
  }

  /**
   * Leaves the cells of a closed notebook.
   *
   * @param notebookId Id of the notebook.
   */
  function forget(notebookId: number): void {
    delete cells.value[notebookId]
  }

  return {
    cells,
    saved,
    load,
    insert,
    move,
    remove,
    rename,
    setText,
    setSource,
    changeDisplay,
    flush,
    forget,
  }
})
