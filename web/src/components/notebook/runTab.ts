/**
 * Result of a run of a cell, in the form of the result tabs of the editors
 * (`QueryTab`), which the grid, the filter and the exports read: from the
 * queries of the batch that runs the cell, or from the run the server kept.
 */

import type { CellRun } from '@/api/generated/CellRun'
import type { GridDisplay } from '@/api/generated/GridDisplay'
import { RUN_PAGE_ROWS } from '@/api/notebooks'
import { awaitingTab } from '@/api/querySession/saved'
import { failed, showsGrid } from '@/api/querySession/selectors'
import { NO_CHART, NO_OUTCOME, NO_PIVOT, type QueryTab } from '@/api/querySession/state'

/**
 * Query that shows a cell, among those of its batch: the one that failed,
 * else the one that returns rows, else the one that runs, else the last one.
 *
 * @param tabs Queries of the batch, in their order.
 */
export function representative(tabs: QueryTab[]): QueryTab | null {
  return (
    tabs.find((tab) => failed(tab)) ??
    tabs.find((tab) => showsGrid(tab)) ??
    tabs.find((tab) => !tab.done) ??
    tabs.at(-1) ??
    null
  )
}

/**
 * Number of pages of the rows of a run.
 *
 * @param run Run.
 */
export function pageCount(run: CellRun): number {
  return Math.ceil(run.row_count / RUN_PAGE_ROWS)
}

/**
 * Tab of a run the server kept, whose rows are still to read.
 *
 * @param run Run that succeeded, or that the user stopped.
 * @param grid Display of the grid of its cell.
 */
export function runTab(run: CellRun, grid: GridDisplay | null): QueryTab {
  const stopped = run.outcome === 'stopped'
  return awaitingTab({
    id: run.id,
    query: 0,
    ordinal: 1,
    sql: run.text,
    name: '',
    pinned: false,
    pivot: NO_PIVOT,
    chart: NO_CHART,
    grid,
    chunks: pageCount(run),
    refresh_refusal: null,
    result: {
      started: true,
      done: true,
      error: null,
      error_detail: stopped ? { code: 'query_interrupted' } : null,
      columns: {
        columns: run.columns.map((column) => column.name),
        right_aligned: run.columns.map((column) => column.right_aligned),
        types: run.columns.map((column) => column.type_info),
        sql: run.text,
        limit: 'not_applicable',
        expected_rows: null,
        execution_us: run.execution_us,
        executed_at: Date.parse(run.ended_at),
      },
      row_count: run.row_count,
      truncated: false,
      verb: run.report?.verb ?? 'other',
      outcome: run.report?.outcome ?? NO_OUTCOME,
      bytes: run.received_bytes,
      transfer_us: run.transfer_us,
    },
  })
}
