import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick, reactive } from 'vue'

import { NO_PIVOT, initialState, schemaChangeSettled } from '../querySession/state'
import { applyMessage, startRefresh, removeTab, startBatch } from '../querySession/reducer'
import { awaitingTab, nextReading, savedTab } from '../querySession/saved'
import {
  batchProgress,
  errorOffset,
  executionDuration,
  failed as hasFailed,
  stoppable,
  refreshState,
  runningStage,
  tabFraction,
  tabProgress,
  transferDuration,
} from '../querySession/selectors'
import {
  MESSAGE_MAX_BYTES,
  parseMessage,
  sessionUrl,
  useQuerySession,
  utf8Length,
} from '../querySession'
import {
  formatRowCount,
  droppedNotices,
  formatWarnings,
  insertedIdLabel,
  outcomeSummary,
  resultLabel,
} from '../querySession/labels'
import type { ResultTab } from '../generated/ResultTab'
import type { ErrorDetail } from '../generated/ErrorDetail'
import type { OutcomeCounts } from '../generated/OutcomeCounts'
import type { ServerMessage } from '../generated/ServerMessage'
import type { StatementOutcome } from '../generated/StatementOutcome'
import type { TabPivot } from '../generated/TabPivot'
import { describe as describeError, plain } from '../messages'
import { MYSQL_CAPABILITIES } from './capabilities'

/**
 * Error message of the server, for the query `query` (`null`: the session).
 */
function failed(query: number | null, detail: ErrorDetail): ServerMessage {
  return { type: 'error', query, message: '', detail }
}

/**
 * Failure of a query whose connection broke.
 */
const LOST: ErrorDetail = {
  code: 'query_failed',
  flavor: 'mariadb',
  cause: { source: 'driver', message: 'Connection to the server is closed.' },
}

/**
 * State of a ready session, on the `xlist` database.
 */
function readyState() {
  const state = initialState()
  applyMessage(state, {
    type: 'ready',
    server: {
      flavor: 'mariadb',
      version: '11.3.2',
      ansi_quotes: false,
      no_backslash_escapes: false,
      oldest_supported: null,
      capabilities: MYSQL_CAPABILITIES,
    },
    namespace: ['xlist'],
    transaction: 'none',
  })
  return state
}

/**
 * Outcome an engine reported: its affected rows, and the counts it gave.
 *
 * @param affected Number of affected rows, `null` if not reported.
 * @param counts Counts reported, the others absent.
 */
function reported(affected: number | null, counts: Partial<OutcomeCounts> = {}): StatementOutcome {
  return {
    affected,
    counts: {
      matched: null,
      changed: null,
      unchanged: null,
      inserted: null,
      replaced: null,
      deleted: null,
      ignored: null,
      ...counts,
    },
    inserted_id: null,
    warnings: null,
    notices: [],
  }
}

describe('applyMessage', () => {
  it('follows a batch of two queries, each in its tab', () => {
    const state = readyState()
    expect(state.status).toBe('ready')
    expect(state.namespace).toEqual(['xlist'])

    startBatch(state)
    expect(state.status).toBe('running')
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'select * from video', start: 0, end: 20 },
        { query: 1, tab: 0, ordinal: 2, sql: 'select * from person', start: 21, end: 42 },
      ],
    })
    expect(state.tabs.map((tab) => tab.sql)).toEqual([
      'select * from video',
      'select * from person',
    ])

    // The messages of the two queries interleave.
    applyMessage(state, {
      type: 'columns',
      query: 1,
      columns: ['id'],
      right_aligned: [true],
      types: [],
      sql: 'x',
      limit: 'added',
      expected_rows: null,
      execution_us: 0,
      executed_at: 0,
    })
    applyMessage(state, {
      type: 'columns',
      query: 0,
      columns: ['id', 'title'],
      right_aligned: [true, false],
      types: [],
      sql: 'y',
      limit: 'added',
      expected_rows: null,
      execution_us: 0,
      executed_at: 0,
    })
    applyMessage(state, { type: 'rows', query: 0, rows: [['1', 'a']] })
    applyMessage(state, { type: 'rows', query: 1, rows: [['7'], ['8']] })
    applyMessage(state, {
      type: 'done',
      query: 1,
      row_count: 2,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      elapsed_ms: 5,
      namespace: ['xlist'],
    })
    applyMessage(state, failed(0, { code: 'query_interrupted' }))
    applyMessage(state, { type: 'batch_done' })

    const [video, person] = state.tabs
    expect(video?.result?.rows).toEqual([['1', 'a']])
    expect(video?.error).toEqual(plain('Requête interrompue par l’utilisateur.'))
    expect(video?.done).toBe(true)
    expect(person?.result?.rows).toEqual([['7'], ['8']])
    expect(person?.result?.elapsedMs).toBe(5)
    expect(person?.done).toBe(true)
    expect(state.status).toBe('ready')
  })

  it('shows each further result of a statement in a tab of its own, after the others', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        {
          query: 0,
          tab: 11,
          ordinal: 1,
          sql: 'CALL report()',
          start: 0,
          end: 13,
          refresh_refusal: 'write',
        },
        { query: 1, tab: 12, ordinal: 2, sql: 'SELECT 1', start: 15, end: 23 },
      ],
    })
    applyMessage(state, { type: 'next_result', statement: 0, query: 2, tab: 13, ordinal: 3 })
    // A further result of an unknown statement, or announced twice, adds nothing.
    applyMessage(state, { type: 'next_result', statement: 7, query: 3, tab: 14, ordinal: 4 })
    applyMessage(state, { type: 'next_result', statement: 0, query: 2, tab: 13, ordinal: 3 })
    applyMessage(state, { type: 'rows', query: 2, rows: [] })

    expect(
      state.tabs.map((tab) => [tab.id, tab.query, tab.number, tab.sql, tab.start, tab.batch]),
    ).toEqual([
      [11, 0, 1, 'CALL report()', 0, state.batch],
      [12, 1, 2, 'SELECT 1', 15, state.batch],
      [13, 2, 3, 'CALL report()', 0, state.batch],
    ])
    // The tab of a further result refuses the refresh as its statement does.
    expect(state.tabs.map((tab) => tab.refreshRefusal)).toEqual(['write', null, 'write'])
  })

  it('follows the current namespace at the end of each query', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'USE shop', start: 0, end: 8 }],
    })
    applyMessage(state, {
      type: 'done',
      query: 0,
      row_count: 0,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      elapsed_ms: 1,
      namespace: ['shop'],
    })
    expect(state.namespace).toEqual(['shop'])
  })

  it('follows the namespace chosen by a use request', () => {
    const state = readyState()
    applyMessage(state, { type: 'namespace', namespace: ['ventes', 'public'] })
    expect(state.namespace).toEqual(['ventes', 'public'])
    expect(state.status).toBe('ready')
  })

  it('follows the databases attached to the session', () => {
    const state = readyState()
    expect(state.databases).toBeNull()
    const databases = [
      { alias: 'main', location: { scheme: 'memory' as const, address: '' } },
      { alias: 'scratch', location: null },
    ]
    applyMessage(state, { type: 'databases', databases })
    expect(state.databases).toEqual(databases)
    expect(state.status).toBe('ready')
  })

  it('keeps the last copy of a database into a file', () => {
    const state = readyState()
    expect(state.backedUp).toBeNull()
    const location = { scheme: 'file' as const, address: 'D:/data/copie.db' }
    applyMessage(state, { type: 'backed_up', alias: 'main', location })
    expect(state.backedUp).toEqual({ alias: 'main', location })
    expect(state.status).toBe('ready')
  })

  it('follows the transaction of the session, open then failed', () => {
    const state = readyState()
    expect(state.transaction).toBe('none')
    applyMessage(state, { type: 'transaction', state: 'open' })
    expect(state.transaction).toBe('open')
    applyMessage(state, { type: 'transaction', state: 'failed' })
    expect(state.transaction).toBe('failed')
    applyMessage(state, { type: 'transaction', state: 'none' })
    expect(state.transaction).toBe('none')
    // A page that comes back during a transaction.
    applyMessage(state, {
      type: 'ready',
      server: {
        flavor: 'mysql',
        version: '8.4.11',
        ansi_quotes: false,
        no_backslash_escapes: false,
        oldest_supported: null,
        capabilities: MYSQL_CAPABILITIES,
      },
      namespace: [],
      transaction: 'open',
    })
    expect(state.transaction).toBe('open')
  })

  it('keeps the session open after a session error', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, failed(null, { code: 'no_query' }))
    expect(state.status).toBe('ready')
    expect(state.error).toEqual(plain('Aucune requête à exécuter.'))
  })

  it('closes the session if the connection to the target server fails', () => {
    const state = initialState()
    applyMessage(state, failed(null, { code: 'missing_version' }))
    expect(state.status).toBe('closed')
  })

  it('keeps the previous tabs until the new ones arrive, except the pinned tabs, and clears the error', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 0, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    state.tabs[1]!.pinned = true
    state.error = plain('ancienne erreur')

    startBatch(state)
    expect(state.error).toBeNull()
    // Nothing disappears before the server announces the new tabs: the tab bar
    // does not empty and fill again.
    expect(state.tabs.map((tab) => tab.sql)).toEqual(['a', 'b'])

    // The new batch replaces the previous tabs at once, except the pinned one;
    // its messages do not touch the latter, which yet carried the same query
    // number in the old batch.
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 1, tab: 0, ordinal: 2, sql: 'c', start: 0, end: 1 }],
    })
    applyMessage(state, { type: 'started', query: 1 }, 1000)
    expect(state.tabs.map((tab) => [tab.sql, tab.startedAt])).toEqual([
      ['b', null],
      ['c', 1000],
    ])
    expect(new Set(state.tabs.map((tab) => tab.id)).size).toBe(2)
  })

  it('removes a closed tab', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    const id = state.tabs[0]!.id
    expect(removeTab(state, id)?.sql).toBe('a')
    expect(state.tabs).toEqual([])
    expect(removeTab(state, id)).toBeUndefined()
  })
})

describe('tabProgress', () => {
  it('goes from waiting to executing, then loading, then done or error', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 0, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    const [first, second] = state.tabs
    expect(tabProgress(first!)).toBe('waiting')

    applyMessage(state, { type: 'started', query: 0 }, 1000)
    expect(tabProgress(first!)).toBe('executing')
    expect(first?.startedAt).toBe(1000)

    applyMessage(state, {
      type: 'columns',
      query: 0,
      columns: ['x'],
      right_aligned: [false],
      types: [],
      sql: 'a',
      limit: 'added',
      expected_rows: null,
      execution_us: 0,
      executed_at: 0,
    })
    expect(tabProgress(first!)).toBe('loading')

    applyMessage(state, {
      type: 'done',
      query: 0,
      row_count: 0,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      elapsed_ms: 1,
      namespace: [],
    })
    expect(tabProgress(first!)).toBe('done')

    applyMessage(state, failed(1, { code: 'write_read_only' }))
    expect(tabProgress(second!)).toBe('error')
  })
})

describe('errorOffset', () => {
  /**
   * State after a batch of two queries whose second one fails at `position`.
   *
   * @param position Character of the query where the engine places its error.
   */
  function failedAt(position: number) {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'SELECT 1', start: 0, end: 8 },
        { query: 1, tab: 0, ordinal: 2, sql: 'SELECT ’é’, nope', start: 10, end: 26 },
      ],
    })
    applyMessage(
      state,
      failed(1, {
        code: 'query_failed',
        flavor: 'postgresql',
        cause: {
          source: 'engine',
          code: '42703',
          name: 'undefined_column',
          message: 'column "nope" does not exist',
          position,
        },
      }),
    )
    return state.tabs[1]!
  }

  const text = 'SELECT 1;\nSELECT ’é’, nope;'

  it('places the error of the engine in the text of the editor', () => {
    const tab = failedAt(13)
    expect(tab.errorAt).toBe(13)
    expect(errorOffset(tab, text)).toBe(text.indexOf('nope'))
    // At the end of the query: its last character.
    expect(errorOffset(failedAt(17), text)).toBe(text.indexOf('nope') + 3)
  })

  it('places nothing once the query changed in the editor, or without a position', () => {
    expect(errorOffset(failedAt(13), 'SELECT 1;\nSELECT 2')).toBeNull()
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    applyMessage(state, failed(0, { code: 'write_read_only' }))
    expect(errorOffset(state.tabs[0]!, 'a')).toBeNull()
  })
})

describe('batchProgress', () => {
  /**
   * Columns of the query `query`, `expected` rows announced.
   */
  function columns(query: number, expected: number | null): ServerMessage {
    return {
      type: 'columns',
      query,
      columns: ['x'],
      right_aligned: [false],
      types: [],
      sql: 'a',
      limit: 'added',
      expected_rows: expected,
      execution_us: 0,
      executed_at: 0,
    }
  }

  /**
   * End of the query `query`.
   */
  function done(query: number): ServerMessage {
    return {
      type: 'done',
      query,
      row_count: 0,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      elapsed_ms: 1,
      namespace: [],
    }
  }

  it('has no progress before the first batch', () => {
    expect(batchProgress(readyState())).toBeNull()
  })

  it('runs from the start of a batch, before its queries are announced', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    applyMessage(state, done(0))
    applyMessage(state, { type: 'batch_done' })

    // The next run: its tabs are not announced yet.
    startBatch(state)
    expect(batchProgress(state)).toEqual({ progress: 'executing', fraction: null })
  })

  it('follows the most advanced stage running, and the mean of the shares known', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 0, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    // Both wait: a share of 0 each.
    expect(batchProgress(state)).toEqual({ progress: 'waiting', fraction: 0 })

    applyMessage(state, { type: 'started', query: 0 }, 1000)
    expect(batchProgress(state)).toEqual({ progress: 'executing', fraction: 0 })

    applyMessage(state, columns(0, 4))
    applyMessage(state, { type: 'rows', query: 0, rows: [['1'], ['2']] })
    expect(batchProgress(state)).toEqual({ progress: 'loading', fraction: 0.25 })

    applyMessage(state, done(0))
    expect(batchProgress(state)).toEqual({ progress: 'waiting', fraction: 0.5 })
  })

  it('has an unknown share when no query running knows its own', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    applyMessage(state, { type: 'started', query: 0 }, 1000)
    expect(batchProgress(state)).toEqual({ progress: 'executing', fraction: null })
  })

  it('ends in error when a query failed, done otherwise', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 0, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    applyMessage(state, done(0))
    applyMessage(state, failed(1, LOST))
    expect(batchProgress(state)).toEqual({ progress: 'error', fraction: 1 })

    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    applyMessage(state, done(0))
    // Only the last batch counts.
    expect(batchProgress(state)).toEqual({ progress: 'done', fraction: 1 })
  })
})

describe('stop of a query', () => {
  /**
   * Session running a batch of one query, which has received two rows.
   */
  function receiving() {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    applyMessage(state, { type: 'started', query: 0 }, 1000)
    applyMessage(state, {
      type: 'columns',
      query: 0,
      columns: ['x'],
      right_aligned: [false],
      types: [],
      sql: 'a',
      limit: 'added',
      expected_rows: 10,
      execution_us: 0,
      executed_at: 0,
    })
    applyMessage(state, { type: 'rows', query: 0, rows: [['1'], ['2']] })
    return state
  }

  it('can be stopped while it runs in the current batch, not once ended', () => {
    const state = receiving()
    const tab = state.tabs[0]!
    expect(stoppable(state, tab)).toBe(true)

    applyMessage(state, failed(0, { code: 'query_interrupted' }))
    expect(stoppable(state, tab)).toBe(false)
  })

  it('keeps the rows received, stopped and not failed', () => {
    const state = receiving()
    applyMessage(state, failed(0, { code: 'query_interrupted' }))
    const tab = state.tabs[0]!
    expect(tab.interrupted).toBe(true)
    expect(hasFailed(tab)).toBe(false)
    expect(tab.result?.rowCount).toBe(2)
    expect(tabProgress(tab)).toBe('stopped')
    expect(tabFraction(tab)).toBe(1)
    expect(batchProgress(state)).toEqual({ progress: 'stopped', fraction: 1 })
  })

  it('tells a failure from a stop', () => {
    const state = receiving()
    applyMessage(state, failed(0, LOST))
    const tab = state.tabs[0]!
    expect(tab.interrupted).toBe(false)
    expect(hasFailed(tab)).toBe(true)
    expect(tabProgress(tab)).toBe('error')
  })

  it('takes back a saved stopped result as stopped', () => {
    const tab = savedTab(
      {
        id: 3,
        query: 0,
        ordinal: 1,
        sql: 'a',
        name: '',
        pinned: false,
        pivot: NO_PIVOT,
        grid: null,
        result: {
          started: true,
          done: true,
          error: 'query interrupted',
          error_detail: { code: 'query_interrupted' },
          columns: null,
          row_count: 0,
          truncated: false,
          verb: 'other',
          outcome: reported(0),
          transfer_us: 0,
          bytes: 0,
        },
        chunks: 0,
        refresh_refusal: null,
      },
      [],
    )
    expect(tab.interrupted).toBe(true)
    expect(tabProgress(tab)).toBe('stopped')
  })
})

describe('durations', () => {
  it('separates the execution from the transfer of the rows', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 0, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    const tab = state.tabs[0]!
    expect(executionDuration(tab, 0)).toBeNull()

    applyMessage(state, { type: 'started', query: 0 }, 1000)
    expect(executionDuration(tab, 1300)).toBe(300)
    expect(transferDuration(tab, 1300)).toBeNull()

    applyMessage(
      state,
      {
        type: 'columns',
        query: 0,
        columns: ['x'],
        right_aligned: [false],
        types: [],
        sql: 'a',
        limit: 'added',
        expected_rows: null,
        execution_us: 0,
        executed_at: 0,
      },
      1400,
    )
    // Columns received: the time measured by the server (here 0 µs in the message).
    tab.result!.executionUs = 380_500
    expect(executionDuration(tab, 2000)).toBe(380.5)
    expect(transferDuration(tab, 2000)).toBe(600)

    applyMessage(
      state,
      {
        type: 'done',
        query: 0,
        row_count: 0,
        truncated: false,
        verb: 'other',
        outcome: reported(0),
        elapsed_ms: 500,
        namespace: [],
      },
      2500,
    )
    expect(executionDuration(tab, 9999)).toBe(380.5)
    expect(transferDuration(tab, 9999)).toBe(1100)
  })

  it('measures the completed share of a query, when it is known', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    const tab = state.tabs[0]!
    expect(tabFraction(tab)).toBe(0)
    applyMessage(state, { type: 'started', query: 0 })
    expect(tabFraction(tab)).toBeNull()
    applyMessage(state, {
      type: 'columns',
      query: 0,
      columns: ['x'],
      right_aligned: [false],
      types: [],
      sql: 'a LIMIT 101',
      limit: 'added',
      expected_rows: 100,
      execution_us: 0,
      executed_at: 0,
    })
    applyMessage(state, { type: 'rows', query: 0, rows: [['1'], ['2'], ['3'], ['4']] })
    expect(tabFraction(tab)).toBe(0.04)
    tab.result!.expectedRows = null
    expect(tabFraction(tab)).toBeNull()
    applyMessage(state, failed(0, LOST))
    expect(tabFraction(tab)).toBe(1)
  })

  it('takes the most advanced of the shares of the rows and of the engine', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }],
    })
    const tab = state.tabs[0]!
    applyMessage(state, { type: 'started', query: 0 })
    const told = (fraction: number | null, stage: string | null) =>
      applyMessage(state, { type: 'progress', query: 0, progress: { fraction, stage } })
    told(0.3, 'Copying to tmp table')
    expect([tabFraction(tab), runningStage(tab)]).toEqual([0.3, 'Copying to tmp table'])
    told(null, 'Sending data')
    expect([tabFraction(tab), runningStage(tab)]).toEqual([null, 'Sending data'])
    told(0.5, null)
    applyMessage(state, {
      type: 'columns',
      query: 0,
      columns: ['x'],
      right_aligned: [false],
      types: [],
      sql: 'a LIMIT 11',
      limit: 'added',
      expected_rows: 10,
      execution_us: 0,
      executed_at: 0,
    })
    applyMessage(state, { type: 'rows', query: 0, rows: [['1'], ['2']] })
    expect(tabFraction(tab)).toBe(0.5)
    applyMessage(state, { type: 'rows', query: 0, rows: [['3'], ['4'], ['5'], ['6']] })
    expect(tabFraction(tab)).toBe(0.6)
    applyMessage(state, {
      type: 'done',
      query: 0,
      row_count: 6,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      elapsed_ms: 1,
      namespace: [],
    })
    // Late: the ended query keeps its share and shows no stage.
    told(0.9, 'Sending data')
    expect([tabFraction(tab), runningStage(tab), tab.engineProgress?.fraction]).toEqual([
      1,
      null,
      0.5,
    ])
  })

  it('counts the volume received per query', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(
      state,
      { type: 'batch', queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'a', start: 0, end: 1 }] },
      0,
      50,
    )
    applyMessage(
      state,
      {
        type: 'columns',
        query: 0,
        columns: ['x'],
        right_aligned: [false],
        types: [],
        sql: 'a',
        limit: 'added',
        expected_rows: null,
        execution_us: 0,
        executed_at: 0,
      },
      0,
      120,
    )
    applyMessage(state, { type: 'rows', query: 0, rows: [['1']] }, 0, 30)
    expect(state.tabs[0]!.bytes).toBe(150)
  })

  it('measures a UTF-8 text in bytes', () => {
    expect(utf8Length('abc')).toBe(3)
    expect(utf8Length('é')).toBe(2)
    expect(utf8Length('€')).toBe(3)
    expect(utf8Length('😀')).toBe(4)
  })

  it('measures a long text by pieces, a surrogate pair astride two of them', () => {
    // The first piece ends after 21,845 code units (64 kB / 3): an emoji starts on each side of
    // this end in turn.
    for (const before of [21_843, 21_844, 21_845, 21_846]) {
      const text = `${'a'.repeat(before)}${'😀'.repeat(3)}${'é€'.repeat(40_000)}`
      expect(utf8Length(text)).toBe(new TextEncoder().encode(text).length)
    }
  })

  it('formats the number of rows, preceded by the kept ones with a filter', () => {
    expect(formatRowCount(1, null)).toBe('1 ligne')
    expect(formatRowCount(5000, null)).toBe('5 000 lignes')
    expect(formatRowCount(5000, 120)).toBe('120 / 5 000 lignes')
  })

  it('sums up the outcome of a statement without rows from its affected rows', () => {
    expect(outcomeSummary('insert', reported(3))).toBe('3 lignes insérées')
    expect(outcomeSummary('insert', reported(1))).toBe('1 ligne insérée')
    expect(outcomeSummary('update', reported(0))).toBe('Aucune ligne modifiée')
    expect(outcomeSummary('delete', reported(2500))).toBe('2 500 lignes supprimées')
    expect(outcomeSummary('truncate', reported(0))).toBe('Table vidée')
    // A count whose meaning depends on the engine.
    expect(outcomeSummary('upsert', reported(4))).toBe('4 lignes concernées')
    expect(outcomeSummary('schema', reported(0))).toBe('Requête exécutée')
    expect(outcomeSummary('other', reported(0))).toBe('Requête exécutée')
    // An engine that reports no count.
    expect(outcomeSummary('delete', reported(null))).toBe('Requête exécutée')
    // A change that goes on after the answer of the engine (ClickHouse).
    expect(outcomeSummary('update', { ...reported(null), started_only: true })).toBe(
      'Modification lancée, encore en cours sur le serveur',
    )
  })

  it('sums up the outcome of a statement without rows from its counts', () => {
    expect(outcomeSummary('insert', reported(1, { inserted: 1, ignored: 1 }))).toBe(
      '1 ligne insérée, 1 ignorée',
    )
    expect(outcomeSummary('insert', reported(3, { inserted: 3, ignored: 0 }))).toBe(
      '3 lignes insérées',
    )
    expect(outcomeSummary('upsert', reported(3, { inserted: 1, changed: 1, unchanged: 1 }))).toBe(
      '1 ligne insérée, 1 modifiée, 1 inchangée',
    )
    expect(outcomeSummary('replace', reported(3, { inserted: 0, replaced: 2 }))).toBe(
      '2 lignes remplacées',
    )
    expect(outcomeSummary('update', reported(2, { matched: 3, changed: 2, unchanged: 1 }))).toBe(
      '2 lignes modifiées sur 3 trouvées',
    )
    expect(outcomeSummary('update', reported(0, { matched: 1, changed: 0, unchanged: 1 }))).toBe(
      'Aucune ligne modifiée sur 1 trouvée',
    )
    expect(outcomeSummary('delete', reported(0, { deleted: 0 }))).toBe('Aucune ligne supprimée')
  })

  it('names the inserted id and the warnings', () => {
    expect(insertedIdLabel({ ...reported(1, { inserted: 1 }), inserted_id: '42' })).toBe(
      'Id inséré : 42',
    )
    expect(insertedIdLabel({ ...reported(3, { inserted: 3 }), inserted_id: '7' })).toBe(
      'Premier id inséré : 7',
    )
    expect(insertedIdLabel(reported(1))).toBeNull()
    expect(formatWarnings(1)).toBe('1 avertissement')
    expect(formatWarnings(3)).toBe('3 avertissements')
  })

  it('counts the warnings the engine did not keep', () => {
    const notice = { level: 'warning' as const, code: '1265', message: 'Data truncated' }
    // Counted, not read yet.
    expect(droppedNotices({ ...reported(1), warnings: 1 })).toBe(0)
    expect(droppedNotices({ ...reported(1), warnings: 1, notices: [notice] })).toBe(0)
    expect(droppedNotices({ ...reported(70), warnings: 70, notices: [notice, notice] })).toBe(68)
  })
})

/**
 * Configuration of the Pivoteur of a tab.
 */
const PIVOT: TabPivot = {
  fields: ['x'],
  config: {
    rows: [{ column: 0, name: '', precision: 'none' }],
    columns: [],
    measures: [],
    filters: [],
  },
}

describe('a batch', () => {
  it('gives a new tab the configuration of the tab it replaces, or none', () => {
    const state = readyState()
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 5, ordinal: 1, sql: 'a', start: 0, end: 1, pivot: PIVOT },
        { query: 1, tab: 6, ordinal: 2, sql: 'b', start: 2, end: 3 },
      ],
    })
    expect(state.tabs.map((tab) => tab.pivot)).toEqual([PIVOT, NO_PIVOT])
  })
})

describe('savedTab', () => {
  it('takes back a saved tab, outside the batches of the session', () => {
    const tab = savedTab(
      {
        id: 42,
        query: 1,
        ordinal: 2,
        sql: 'SELECT x FROM t',
        name: 'Gardé',
        pinned: true,
        pivot: PIVOT,
        grid: null,
        result: {
          started: true,
          done: true,
          error: null,
          error_detail: null,
          columns: {
            columns: ['x'],
            right_aligned: [true],
            types: [],
            sql: 'SELECT x FROM t LIMIT 1001',
            limit: 'added',
            expected_rows: 1000,
            execution_us: 1500,
            executed_at: 1_792_500_000_000,
          },
          row_count: 2,
          truncated: false,
          verb: 'other',
          outcome: reported(0),
          transfer_us: 4000,
          bytes: 120,
        },
        chunks: 1,
        refresh_refusal: null,
      },
      [['1'], ['2']],
    )
    expect([tab.id, tab.batch, tab.pinned, tab.name]).toEqual([42, 0, true, 'Gardé'])
    expect(tab.pivot).toBe(PIVOT)
    expect(tab.result?.rows).toEqual([['1'], ['2']])
    expect(tab.result?.rowCount).toBe(2)
    expect(tab.result?.executedAt).toBe(1_792_500_000_000)
    expect(executionDuration(tab, 0)).toBe(1.5)
    expect(transferDuration(tab, 0)).toBe(4)
    expect(tabProgress(tab)).toBe('done')
  })
})

describe('resume', () => {
  it('takes back the last batch in its tabs, which the next messages continue', () => {
    const state = readyState()
    state.tabs = [
      savedTab(
        {
          id: 7,
          query: 0,
          ordinal: 1,
          sql: 'SELECT 1',
          name: 'Mon onglet',
          pinned: false,
          pivot: PIVOT,
          grid: null,
          result: {
            started: false,
            done: false,
            error: null,
            error_detail: null,
            columns: null,
            row_count: 0,
            truncated: false,
            verb: 'other',
            outcome: reported(0),
            transfer_us: 0,
            bytes: 0,
          },
          chunks: 0,
          refresh_refusal: null,
        },
        [],
      ),
    ]
    state.tabs[0]!.filter = { text: 'a', column: 0 }
    state.tabs[0]!.filterOpen = true
    const running = {
      started: true,
      done: false,
      error: null,
      error_detail: null,
      columns: {
        columns: ['x'],
        right_aligned: [true],
        types: [],
        sql: 'SELECT x FROM t LIMIT 1001',
        limit: 'added' as const,
        expected_rows: 1000,
        execution_us: 2000,
        executed_at: 0,
      },
      row_count: 1,
      truncated: false,
      verb: 'other' as const,
      outcome: reported(0),
      transfer_us: 0,
      bytes: 50,
    }
    applyMessage(
      state,
      {
        type: 'resume',
        running: true,
        queries: [
          {
            query: 0,
            tab: 7,
            ordinal: 1,
            sql: 'SELECT x FROM t',
            result: running,
            resumed_rows: 1,
            started_us_ago: 5_000_000,
            columns_us_ago: 3_000_000,
            refresh: false,
            refresh_refusal: null,
          },
          {
            query: 1,
            tab: 8,
            ordinal: 2,
            sql: 'SELECT 2',
            result: { ...running, columns: null, started: false, row_count: 0 },
            resumed_rows: 0,
            started_us_ago: null,
            columns_us_ago: null,
            refresh: false,
            refresh_refusal: null,
          },
        ],
      },
      10_000,
    )
    expect(state.status).toBe('running')
    expect(state.tabs.map((tab) => [tab.id, tab.name, tab.batch])).toEqual([
      [7, 'Mon onglet', 1],
      [8, null, 1],
    ])
    const [first, second] = state.tabs
    // The user filter and the configuration of the Pivoteur stay, as the name.
    expect([first!.filter, first!.filterOpen]).toEqual([{ text: 'a', column: 0 }, true])
    expect([first!.pivot, second!.pivot]).toEqual([PIVOT, NO_PIVOT])
    expect([first!.startedAt, first!.columnsAt]).toEqual([5_000, 7_000])
    expect(tabProgress(second!)).toBe('waiting')

    // The rows received so far come first, without counting again in the volume.
    applyMessage(state, { type: 'resumed_rows', query: 0, rows: [['1']] }, 10_050, 30)
    expect([first!.result?.rows, first!.bytes]).toEqual([[['1']], 50])
    applyMessage(state, { type: 'rows', query: 0, rows: [['2']] }, 10_100)
    expect(first!.result?.rowCount).toBe(2)
    expect(transferDuration(first!, 10_100)).toBe(3_100)
  })

  it('waits for the rows of an ended query before it counts as ended', () => {
    const state = readyState()
    const ended = {
      started: true,
      done: true,
      error: null,
      error_detail: null,
      columns: {
        columns: ['x'],
        right_aligned: [true],
        types: [],
        sql: 'SELECT x FROM t',
        limit: 'user_limit' as const,
        expected_rows: 50_000_000,
        execution_us: 2000,
        executed_at: 0,
      },
      row_count: 3,
      truncated: false,
      verb: 'other' as const,
      outcome: reported(0),
      transfer_us: 9000,
      bytes: 90,
    }
    applyMessage(state, {
      type: 'resume',
      running: false,
      queries: [
        {
          query: 0,
          tab: 7,
          ordinal: 1,
          sql: 'SELECT x FROM t',
          result: ended,
          resumed_rows: 3,
          started_us_ago: null,
          columns_us_ago: null,
          refresh: false,
          refresh_refusal: null,
        },
      ],
    })
    const tab = state.tabs[0]!
    expect([tab.done, tabProgress(tab), tabFraction(tab)]).toEqual([false, 'loading', 0])

    applyMessage(state, { type: 'resumed_rows', query: 0, rows: [['1'], ['2']] })
    expect([tab.done, tabFraction(tab)]).toEqual([false, 2 / 3])
    applyMessage(state, { type: 'resumed_rows', query: 0, rows: [['3']] })
    expect([tab.done, tab.awaitedRows, tab.result?.rowCount]).toEqual([true, null, 3])
    expect(tabProgress(tab)).toBe('done')
  })
})

/**
 * Columns message of the query number `query`, executed at `executedAt`.
 */
function columns(query: number, executedAt: number): ServerMessage {
  return {
    type: 'columns',
    query,
    columns: ['x'],
    right_aligned: [true],
    types: [],
    sql: 'SELECT x FROM t',
    limit: 'added',
    expected_rows: null,
    execution_us: 0,
    executed_at: executedAt,
  }
}

/**
 * Done message of the query number `query`.
 */
function done(query: number): ServerMessage {
  return {
    type: 'done',
    query,
    row_count: 1,
    truncated: false,
    verb: 'other',
    outcome: reported(0),
    elapsed_ms: 1,
    namespace: [],
  }
}

/**
 * Ready session with two ended tabs, ids 7 and 8: its second query's tab,
 * with a row executed at 1000.
 */
function stateWithResult() {
  const state = readyState()
  startBatch(state)
  applyMessage(state, {
    type: 'batch',
    queries: [
      { query: 0, tab: 7, ordinal: 1, sql: 'SELECT 1', start: 0, end: 8 },
      { query: 1, tab: 8, ordinal: 2, sql: 'SELECT x FROM t', start: 9, end: 24 },
    ],
  })
  for (const query of [0, 1]) {
    applyMessage(state, columns(query, 1000))
    applyMessage(state, { type: 'rows', query, rows: [['old']] })
    applyMessage(state, done(query))
  }
  applyMessage(state, { type: 'batch_done' })
  return { state, tab: state.tabs[1]! }
}

describe('numbers of the tabs', () => {
  it('takes the number of each new tab from the server, and keeps it on resuming', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [
        { query: 0, tab: 7, ordinal: 4, sql: 'a', start: 0, end: 1 },
        { query: 1, tab: 8, ordinal: 5, sql: 'b', start: 2, end: 3 },
      ],
    })
    expect(state.tabs.map((tab) => resultLabel(tab.number))).toEqual([
      'Résultat No 4',
      'Résultat No 5',
    ])

    // A page reloaded during the batch: the tab gets its number from the server.
    const resumed = initialState()
    applyMessage(resumed, {
      type: 'resume',
      running: true,
      queries: [
        {
          query: 1,
          tab: 8,
          ordinal: 5,
          sql: 'b',
          result: { ...saved(8, 0, 0).result, done: false },
          resumed_rows: 0,
          started_us_ago: null,
          columns_us_ago: null,
          refresh: false,
          refresh_refusal: null,
        },
      ],
    })
    expect(resumed.tabs.map((tab) => tab.number)).toEqual([5])
  })

  it('numbers a saved tab with its saved number', () => {
    expect(savedTab({ ...saved(3, 0, 0), query: 0, ordinal: 12 }, []).number).toBe(12)
  })
})

describe('refresh', () => {
  it('refuses the refresh of a query that only runs again from the editor', () => {
    const { state, tab } = stateWithResult()
    tab.refreshRefusal = 'block'
    expect(refreshState(state, tab)).toBe('refused')
  })

  it('runs the query again in its tab, the other tabs and its number kept', () => {
    const { state, tab } = stateWithResult()
    expect(refreshState(state, tab)).toBe('idle')

    startRefresh(state, tab)
    expect(state.status).toBe('running')
    expect(refreshState(state, tab)).toBe('running')
    expect(refreshState(state, state.tabs[0]!)).toBe('idle')
    // The previous result stays until the new columns arrive.
    expect(tab.result).toBeNull()
    expect(tab.previous?.result?.rows).toEqual([['old']])

    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 8, ordinal: 0, sql: 'SELECT x FROM t', start: 0, end: 15 }],
    })
    expect(state.tabs.map((item) => item.id)).toEqual([7, 8])
    applyMessage(state, columns(0, 2000))
    applyMessage(state, { type: 'rows', query: 0, rows: [['new']] })
    applyMessage(state, done(0))
    applyMessage(state, { type: 'batch_done' })

    expect(tab.result?.rows).toEqual([['new']])
    expect(tab.result?.executedAt).toBe(2000)
    expect([tab.previous, tab.number]).toEqual([null, 2])
    expect(refreshState(state, tab)).toBe('idle')
  })

  it('gives the tab back as it was when stopped, with the error when it fails', () => {
    const { state, tab } = stateWithResult()
    const before = { ...tab }

    startRefresh(state, tab)
    applyMessage(state, columns(0, 2000))
    applyMessage(state, { type: 'rows', query: 0, rows: [['new']] })
    tab.previous!.stopped = true
    applyMessage(state, failed(0, { code: 'query_interrupted' }))
    expect(tab.result?.rows).toEqual([['old']])
    expect([tab.error, tab.done, tab.previous]).toEqual([null, true, null])
    expect({ ...tab, batch: before.batch, query: before.query }).toEqual(before)
    applyMessage(state, { type: 'batch_done' })

    startRefresh(state, tab)
    applyMessage(state, failed(0, LOST))
    expect(tab.result?.rows).toEqual([['old']])
    expect([tab.error, tab.previous]).toEqual([describeError(LOST), null])
    applyMessage(state, { type: 'batch_done' })
    expect(refreshState(state, tab)).toBe('idle')
  })

  it('waits in the queue during a batch, and is not offered for a running query', () => {
    const { state, tab } = stateWithResult()
    state.refreshQueue.push(tab.id)
    expect(refreshState(state, tab)).toBe('queued')
    removeTab(state, tab.id)
    expect(state.refreshQueue).toEqual([])

    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 9, ordinal: 1, sql: 'SELECT 1', start: 0, end: 8 }],
    })
    const running = state.tabs[0]!
    expect(refreshState(state, running)).toBe('unavailable')
    applyMessage(state, done(0))
    expect(refreshState(state, running)).toBe('idle')
    // A closed session opens again for the refresh.
    state.status = 'closed'
    expect(refreshState(state, running)).toBe('idle')
    state.status = 'connecting'
    expect(refreshState(state, running)).toBe('unavailable')
  })

  it('keeps the previous result of a refresh resumed after a reconnection', () => {
    const { state, tab } = stateWithResult()
    const running = {
      started: true,
      done: false,
      error: null,
      error_detail: null,
      columns: null,
      row_count: 0,
      truncated: false,
      verb: 'other' as const,
      outcome: reported(0),
      transfer_us: 0,
      bytes: 0,
    }
    applyMessage(state, {
      type: 'resume',
      running: true,
      queries: [
        {
          query: 0,
          tab: 8,
          ordinal: 1,
          sql: 'SELECT x FROM t',
          result: running,
          resumed_rows: 0,
          started_us_ago: 1000,
          columns_us_ago: null,
          refresh: true,
          refresh_refusal: null,
        },
      ],
    })
    const resumed = state.tabs[1]!
    expect([resumed.id, resumed.number, resumed.result]).toEqual([8, 2, null])
    expect(resumed.previous?.result?.rows).toEqual(tab.result?.rows)

    applyMessage(state, failed(0, { code: 'query_interrupted' }))
    expect(resumed.result?.rows).toEqual([['old']])
  })
})

describe('sessionUrl', () => {
  it('follows the protocol of the page', () => {
    expect(sessionUrl(3, { protocol: 'http:', host: 'localhost:5173' } as Location)).toBe(
      'ws://localhost:5173/api/editors/3/session',
    )
    expect(sessionUrl(3, { protocol: 'https:', host: 'prisme.example' } as Location)).toBe(
      'wss://prisme.example/api/editors/3/session',
    )
  })

  it('carries the namespace to open the session on, encoded', () => {
    const location = { protocol: 'http:', host: 'localhost:5173' } as Location
    expect(sessionUrl(3, location, ['my shop&co'])).toBe(
      'ws://localhost:5173/api/editors/3/session?namespace=%5B%22my+shop%26co%22%5D',
    )
    expect(sessionUrl(3, location, [])).toBe(
      'ws://localhost:5173/api/editors/3/session?namespace=%5B%5D',
    )
  })
})

describe('parseMessage', () => {
  it('reads a message of the server', () => {
    expect(parseMessage('{"type":"batch_done"}')).toEqual({ type: 'batch_done' })
  })

  it('returns null for a text that is not JSON, instead of throwing', () => {
    expect(parseMessage('{"type":')).toBeNull()
    expect(parseMessage('')).toBeNull()
  })
})

/**
 * Saved tab of an ended query of `rows` rows, in `chunks` chunks.
 */
function saved(id: number, rows: number, chunks: number): ResultTab {
  return {
    id,
    query: 0,
    ordinal: 1,
    sql: `SELECT ${id}`,
    name: '',
    pinned: false,
    pivot: NO_PIVOT,
    grid: null,
    result: {
      started: true,
      done: true,
      error: null,
      error_detail: null,
      columns: {
        columns: ['x'],
        right_aligned: [true],
        types: [],
        sql: `SELECT ${id}`,
        limit: 'user_limit',
        expected_rows: rows,
        execution_us: 2000,
        executed_at: 0,
      },
      row_count: rows,
      truncated: false,
      verb: 'other',
      outcome: reported(0),
      transfer_us: 9000,
      bytes: 90,
    },
    chunks,
    refresh_refusal: null,
  }
}

describe('saved tabs read in the background', () => {
  it('shows a saved tab at once, running until its rows are read', () => {
    const tab = awaitingTab(saved(4, 3, 2))
    expect([tab.done, tab.awaitedRows, tab.result?.rowCount]).toEqual([false, 3, 0])
    expect([tabProgress(tab), tabFraction(tab)]).toEqual(['loading', 0])
    // The durations stay those measured by the server.
    expect(transferDuration(tab, 1_000_000)).toBe(9)
  })

  it('leaves a tab without rows to read as it was saved', () => {
    expect(awaitingTab(saved(4, 0, 0)).done).toBe(true)
  })

  it('receives the rows of the chunks, then ends the tab with its last chunk', () => {
    const state = readyState()
    state.tabs = [awaitingTab(saved(4, 3, 2))]
    const tab = state.tabs[0]!
    applyMessage(state, { type: 'saved_rows', tab, rows: [['1'], ['2']], last: false, cut: false })
    expect([tab.done, tabFraction(tab)]).toEqual([false, 2 / 3])
    applyMessage(state, { type: 'saved_rows', tab, rows: [['3']], last: true, cut: false })
    expect([tab.done, tab.awaitedRows, tab.result?.rows]).toEqual([
      true,
      null,
      [['1'], ['2'], ['3']],
    ])
  })

  it('ends a tab at its last chunk, even with fewer rows than announced', () => {
    const state = readyState()
    state.tabs = [awaitingTab(saved(4, 3, 1))]
    const tab = state.tabs[0]!
    applyMessage(state, { type: 'saved_rows', tab, rows: [['1']], last: true, cut: false })
    expect([tab.done, tab.awaitedRows]).toEqual([true, null])
  })

  it('keeps the rows read before a failure, as a result cut short', () => {
    const state = readyState()
    state.tabs = [awaitingTab(saved(4, 3, 2))]
    const tab = state.tabs[0]!
    applyMessage(state, { type: 'saved_rows', tab, rows: [['1']], last: false, cut: false })
    applyMessage(state, { type: 'saved_rows', tab, rows: [], last: true, cut: true })
    expect([tab.done, tab.interrupted, tab.result?.rowCount]).toEqual([true, true, 1])
    expect(tabProgress(tab)).toBe('stopped')
    expect(hasFailed(tab)).toBe(false)
  })

  it('drops the rows of a tab taken back by resume, whose rows come again', () => {
    const state = readyState()
    state.tabs = [awaitingTab(saved(4, 3, 2))]
    const read = state.tabs[0]!
    applyMessage(state, {
      type: 'resume',
      running: false,
      queries: [
        {
          query: 0,
          tab: 4,
          ordinal: 1,
          sql: 'SELECT 4',
          result: saved(4, 3, 2).result,
          resumed_rows: 3,
          started_us_ago: null,
          columns_us_ago: null,
          refresh: false,
          refresh_refusal: null,
        },
      ],
    })
    applyMessage(state, { type: 'saved_rows', tab: read, rows: [['1']], last: false, cut: false })
    const resumed = state.tabs[0]!
    expect(resumed).not.toBe(read)
    expect([resumed.result?.rowCount, resumed.awaitedRows]).toEqual([0, 3])
  })

  it('reads the tab shown first, then the others in the order of the tabs', () => {
    const tabs = [saved(1, 1, 1), saved(2, 1, 2), saved(3, 1, 1)].map(awaitingTab)
    const readings = tabs.map((tab) => ({ tab, chunks: tab.id === 2 ? 2 : 1, next: 0 }))
    expect(nextReading(tabs, readings, 3)?.tab.id).toBe(3)
    readings[2]!.next = 1
    expect(nextReading(tabs, readings, 3)?.tab.id).toBe(1)
    // A tab moved first comes first; a closed tab is no longer read.
    expect(nextReading([tabs[1]!, tabs[0]!], readings, undefined)?.tab.id).toBe(2)
    expect(nextReading([tabs[2]!], readings, undefined)).toBeUndefined()
  })
})

/**
 * WebSocket of the tests: it keeps the sessions opened, without a network.
 */
class FakeSocket {
  static opened: FakeSocket[] = []

  /**
   * Listeners of the page, by event.
   */
  listeners = new Map<string, ((event: { data?: string }) => void)[]>()

  /**
   * Messages sent by the page, parsed.
   */
  sent: unknown[] = []

  constructor(public url: string) {
    FakeSocket.opened.push(this)
  }

  addEventListener(type: string, listener: (event: { data?: string }) => void): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener])
  }

  send(data: string): void {
    this.sent.push(JSON.parse(data))
  }

  close(): void {
    //
  }

  /**
   * Delivers an event of the server to the page: a message, or the closing.
   *
   * @param type Type of the event.
   * @param message Message of the server, for `message`.
   */
  emit(type: 'message' | 'close', message?: ServerMessage): void {
    const event = message === undefined ? {} : { data: JSON.stringify(message) }
    for (const listener of this.listeners.get(type) ?? []) {
      listener(event)
    }
  }
}

/**
 * `ready` message of a session on the `shop` database.
 */
const READY: ServerMessage = {
  type: 'ready',
  server: {
    flavor: 'mariadb',
    version: '11.3.2',
    ansi_quotes: false,
    no_backslash_escapes: false,
    oldest_supported: null,
    capabilities: MYSQL_CAPABILITIES,
  },
  namespace: ['shop'],
  transaction: 'none',
}

describe('useQuerySession', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.useRealTimers()
    FakeSocket.opened = []
  })

  it('refuses to send a text larger than a message of the session', async () => {
    vi.stubGlobal('WebSocket', FakeSocket)
    const scope = effectScope()
    const session = scope.run(() =>
      useQuerySession(
        1,
        () => Promise.resolve([]),
        () => Promise.resolve([]),
        () => undefined,
      ),
    )!
    await vi.waitFor(() => expect(FakeSocket.opened).toHaveLength(1))
    const socket = FakeSocket.opened[0]!
    socket.emit('message', READY)
    await vi.waitFor(() => expect(session.state.status).toBe('ready'))

    session.run('-'.repeat(MESSAGE_MAX_BYTES))
    expect(socket.sent).toEqual([])
    expect(session.state.status).toBe('ready')
    expect(session.state.error).toEqual(
      plain('Texte trop volumineux pour être exécuté : 64 Mo, 64 Mo au plus.'),
    )

    session.run('SELECT 1')
    expect(socket.sent).toEqual([{ type: 'run', sql: 'SELECT 1' }])
    expect(session.state.error).toBeNull()
    scope.stop()
  })

  it('opens the WebSocket at once, then reads the rows, the tab shown first', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('WebSocket', FakeSocket)
    const asked: [number, number][] = []
    /**
     * Chunks asked, answered only once the test lets them go.
     */
    const answers: (() => void)[] = []
    const shown = reactive({ id: 2 })
    const scope = effectScope()
    const session = scope.run(() =>
      useQuerySession(
        1,
        () => Promise.resolve([saved(1, 2, 2), saved(2, 1, 1)]),
        (tab, position) => {
          asked.push([tab, position])
          return new Promise((resolve) => answers.push(() => resolve([[`${tab}.${position}`]])))
        },
        () => shown.id,
      ),
    )!
    await vi.waitFor(() => expect(asked).toHaveLength(1))
    expect(FakeSocket.opened).toHaveLength(1)
    expect(session.state.loading).toBe(false)
    expect(session.state.tabs.map((tab) => [tab.id, tab.done])).toEqual([
      [1, false],
      [2, false],
    ])
    expect(asked).toEqual([[2, 0]])

    answers.shift()!()
    await vi.waitFor(() => expect(asked).toHaveLength(2))
    vi.advanceTimersByTime(100)
    await nextTick()
    expect(session.state.tabs[1]!.done).toBe(true)
    expect(asked).toEqual([
      [2, 0],
      [1, 0],
    ])

    answers.shift()!()
    await vi.waitFor(() => expect(asked).toHaveLength(3))
    answers.shift()!()
    await vi.waitFor(() => {
      vi.advanceTimersByTime(100)
      expect(session.state.tabs[0]!.result?.rows).toEqual([['1.0'], ['1.1']])
    })
    expect(session.state.tabs[0]!.done).toBe(true)
    scope.stop()
  })
  it('reopens a closed session for a run, which waits for it to be ready', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('WebSocket', FakeSocket)
    const scope = effectScope()
    const session = scope.run(() =>
      useQuerySession(
        1,
        () => Promise.resolve([]),
        () => Promise.resolve([]),
        () => undefined,
        ['billing'],
      ),
    )!
    await vi.waitFor(() => expect(FakeSocket.opened).toHaveLength(1))
    const first = FakeSocket.opened[0]!
    expect(first.url).toContain('?namespace=%5B%22billing%22%5D')
    first.emit('message', READY)
    first.emit('close')
    vi.advanceTimersByTime(100)
    expect(session.state.status).toBe('closed')

    session.run('SELECT 1', { cursor: 0 })
    expect(session.state.status).toBe('connecting')
    expect(FakeSocket.opened).toHaveLength(2)
    // Opened again on the namespace the server saved, not on that of the first opening.
    const second = FakeSocket.opened[1]!
    expect(second.url).not.toContain('?namespace=')
    expect(second.sent).toEqual([])

    second.emit('message', READY)
    vi.advanceTimersByTime(100)
    expect(second.sent).toEqual([{ type: 'run', sql: 'SELECT 1', cursor: 0 }])
    expect(session.state.status).toBe('running')
    scope.stop()
  })

  it('drops the waiting run when the reopened session fails to open', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('WebSocket', FakeSocket)
    const scope = effectScope()
    const session = scope.run(() =>
      useQuerySession(
        1,
        () => Promise.resolve([]),
        () => Promise.resolve([]),
        () => undefined,
      ),
    )!
    await vi.waitFor(() => expect(FakeSocket.opened).toHaveLength(1))
    FakeSocket.opened[0]!.emit('close')
    vi.advanceTimersByTime(100)

    session.run('SELECT 1')
    const second = FakeSocket.opened[1]!
    second.emit('close')
    vi.advanceTimersByTime(100)
    expect(session.state.status).toBe('closed')

    // "Reconnecter": the run asked before does not come back.
    session.reopen()
    const third = FakeSocket.opened[2]!
    third.emit('message', READY)
    vi.advanceTimersByTime(100)
    expect(third.sent).toEqual([])
    expect(session.state.status).toBe('ready')
    scope.stop()
  })
})

describe('schemaChangeSettled', () => {
  /**
   * Runs one query of the given verb to its end in a ready session.
   */
  function runStatement(state: ReturnType<typeof readyState>, verb: 'schema' | 'other') {
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'q', start: 0, end: 1 }],
    })
    applyMessage(state, { ...done(0), verb } as ServerMessage)
  }

  it('is false until a schema statement succeeds', () => {
    const state = readyState()
    expect(schemaChangeSettled(state)).toBe(false)
    runStatement(state, 'other')
    applyMessage(state, { type: 'batch_done' })
    expect(state.schemaChanged).toBe(false)
    expect(schemaChangeSettled(state)).toBe(false)
  })

  it('waits for the end of the batch', () => {
    const state = readyState()
    runStatement(state, 'schema')
    expect(state.schemaChanged).toBe(true)
    expect(schemaChangeSettled(state)).toBe(false)
    applyMessage(state, { type: 'batch_done' })
    expect(schemaChangeSettled(state)).toBe(true)
  })

  it('waits for the end of an open transaction', () => {
    const state = readyState()
    applyMessage(state, { type: 'transaction', state: 'open' })
    runStatement(state, 'schema')
    applyMessage(state, { type: 'batch_done' })
    expect(schemaChangeSettled(state)).toBe(false)
    applyMessage(state, { type: 'transaction', state: 'none' })
    expect(schemaChangeSettled(state)).toBe(true)
  })

  it('ignores a failed schema statement', () => {
    const state = readyState()
    startBatch(state)
    applyMessage(state, {
      type: 'batch',
      queries: [{ query: 0, tab: 0, ordinal: 1, sql: 'q', start: 0, end: 1 }],
    })
    applyMessage(state, failed(0, { code: 'no_query' }))
    applyMessage(state, { type: 'batch_done' })
    expect(state.schemaChanged).toBe(false)
  })
})
