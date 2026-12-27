/**
 * Tabs saved by the server, read back on opening (`savedTab`, `awaitingTab`)
 * with their rows chunk by chunk (`nextReading`).
 */

import type { ResultTab } from '../generated/ResultTab'
import { describe, plain } from '../messages'
import { type Cell, type QueryTab, savedGrid } from './state'
import { markRaw } from 'vue'

/**
 * Interface tab built from a result tab saved by the server. It belongs to no
 * batch of the session (batch 0): the server's messages no longer touch it.
 * Its durations are those measured by the server; the rows stay outside Vue's
 * reactivity.
 *
 * @param saved Saved tab.
 * @param rows Its rows, read from its chunks.
 */
export function savedTab(saved: ResultTab, rows: Cell[][]): QueryTab {
  const { result } = saved
  const columns = result.columns
  return {
    id: saved.id,
    batch: 0,
    query: saved.query,
    number: saved.ordinal,
    sql: saved.sql,
    start: null,
    result:
      columns === null
        ? null
        : {
            sql: columns.sql,
            limit: columns.limit,
            expectedRows: columns.expected_rows,
            executionUs: columns.execution_us,
            executedAt: columns.executed_at,
            columns: columns.columns,
            rightAligned: columns.right_aligned,
            columnTypes: columns.types,
            rows: markRaw(rows),
            rowCount: rows.length,
            truncated: result.truncated,
            verb: result.verb,
            outcome: result.outcome,
            elapsedMs: 0,
          },
    // A result saved before the details existed shows its English text.
    error:
      result.error_detail !== null
        ? describe(result.error_detail, saved.sql)
        : result.error === null
          ? null
          : plain(result.error),
    errorAt: null,
    done: result.done,
    interrupted: result.error_detail?.code === 'query_interrupted',
    startedAt: result.started ? 0 : null,
    engineProgress: null,
    columnsAt: columns === null ? null : 0,
    endedAt: result.done ? result.transfer_us / 1000 : null,
    bytes: result.bytes,
    pinned: saved.pinned,
    name: saved.name === '' ? null : saved.name,
    previous: null,
    refreshRefusal: saved.refresh_refusal,
    ...savedGrid(saved.grid),
    pivot: saved.pivot,
    chart: saved.chart,
    awaitedRows: null,
  }
}

/**
 * Interface tab of a saved tab whose rows are still to read from its chunks:
 * shown at once, with its columns. An ended query counts as running until
 * its last row (`awaitedRows`), as a query being received.
 *
 * @param saved Saved tab.
 */
export function awaitingTab(saved: ResultTab): QueryTab {
  const tab = savedTab(saved, [])
  if (tab.done && tab.result !== null && saved.chunks > 0) {
    tab.done = false
    tab.awaitedRows = saved.result.row_count
  }
  return tab
}

/**
 * Reading of the chunks of a saved tab.
 */
export interface ChunkReading {
  /**
   * Tab read, as it stands in the state of the session.
   */
  tab: QueryTab
  /**
   * Number of its chunks.
   */
  chunks: number
  /**
   * Rank of the next chunk to read.
   */
  next: number
}

/**
 * Next reading to advance by a chunk: that of the tab shown, if it still
 * has some, otherwise the first in the order of the tabs. A tab closed, or
 * taken back by `resume` (another object), is no longer read. `undefined`
 * once there is nothing left to read.
 *
 * @param tabs Tabs of the session.
 * @param readings Readings of the saved tabs.
 * @param shown Id of the tab shown, if any.
 */
export function nextReading(
  tabs: QueryTab[],
  readings: ChunkReading[],
  shown: number | undefined,
): ChunkReading | undefined {
  const open = readings.filter((reading) => reading.next < reading.chunks)
  const first = tabs.find((tab) => tab.id === shown && open.some((reading) => reading.tab === tab))
  const chosen = first ?? tabs.find((tab) => open.some((reading) => reading.tab === tab))
  return open.find((reading) => reading.tab === chosen)
}
