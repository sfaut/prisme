/**
 * Query session on a saved connection, over a WebSocket.
 *
 * The client sends (`run`) the editor's whole text, with the cursor position
 * to run only the query found there (Ctrl+Enter), or without a cursor to run
 * in parallel the queries touched by the selected passages, or all of them
 * (Ctrl+Shift+Enter), or only the selected text (`exact`, "Exécuter
 * précisément"). The server announces the queries
 * of the batch (`batch`), then streams their results, each message carrying
 * the number of its query: `started` when it starts (in parallel, it may wait
 * for its turn), `columns`, batches of `rows`, then `done` (or `error`).
 * `batch_done` closes the batch. `cancel` stops all the running queries,
 * `cancel_query` a single one. The protocol is described in
 * `crates/server/src/query_session/protocol.rs`.
 *
 * Each query has its tab. A new batch replaces the tabs of the previous one,
 * except those the user pinned; a tab can also be renamed or closed (its
 * query is then stopped if it is running). A tab also carries the user filter
 * of its grid (`filter`), which a refresh and a resumed session keep.
 *
 * A tab can be refreshed: its query runs again alone, as a batch of its own
 * (`run` with the tab's id), and the other tabs stay. While a batch runs, the
 * refresh waits for its end (`refreshQueue`). The previous result stays
 * displayed until the new columns arrive; if the refresh is stopped, the tab
 * gets its previous result back as it was, and if it fails, with the error
 * above it (`previous`).
 *
 * The session is that of an editor, or that of the cells of a notebook on one
 * of their sources, whose runs `notebookRuns.ts` follows. For an editor, the
 * server saves its results as they run, and gives each tab the id of its
 * record. On opening, the session reads the list of the saved tabs and shows them at once, with their
 * columns (`awaitingTab`), then opens the WebSocket without waiting for their
 * rows. These are read in the background, chunk by chunk, the tab shown
 * first (`nextReading`), and received as those of a query: through the same
 * grouping of the messages (`saved_rows`), the tab counting as running until
 * its last row (`awaitedRows`), so that the grid and the Pivoteur follow
 * them, and the editor stays usable. On the server side, the session outlives
 * the page for the delay set on its connection: the WebSocket reattaches to
 * it, and then receives its last batch where it stands (`resume`,
 * `resumedTab`), the rows received so far (`resumed_rows`), then the next
 * messages, which continue it. A tab taken back this way is no longer read
 * from its chunks.
 *
 * `applyMessage` updates the state message by message; it depends neither on
 * Vue nor on the WebSocket, which makes it simple to test. `useQuerySession`
 * uses it to expose a reactive state to the components. The parts of the
 * session are in `querySession/`: its state (`state`), its changes
 * (`reducer`), what its tabs show (`selectors`, `labels`), and its saved tabs
 * (`saved`).
 */

import { errorMessage } from './errorMessage'
import { MEGABYTE, megabytes, plain } from './messages'
import { i18n } from '@/i18n'
import type { ClientMessage } from './generated/ClientMessage'
import type { Namespace } from './generated/Namespace'
import type { ResultTab } from './generated/ResultTab'
import type { ServerMessage } from './generated/ServerMessage'
import {
  applyMessage,
  endRefresh,
  removeTab,
  startBatch,
  startRefresh,
  tabOf,
} from './querySession/reducer'
import { type ChunkReading, awaitingTab, nextReading } from './querySession/saved'
import { refreshState, stoppable } from './querySession/selectors'
import {
  type Cell,
  type QueryTab,
  type RunTarget,
  type SessionMessage,
  initialState,
} from './querySession/state'
import { readRows } from './rowsText'
import { markRaw, onScopeDispose, reactive } from 'vue'

/**
 * Grouping delay of the received messages, in milliseconds: the interface is
 * redrawn at most once per delay, whatever the number of row batches
 * received, which keeps it responsive while running.
 */
const FLUSH_DELAY = 100

/**
 * Largest message sent to a session, in bytes of UTF-8: the server closes
 * the session on a larger one (`query_session::MESSAGE_MAX_BYTES`, 64 Mo),
 * so that a larger run request is refused before it leaves.
 */
export const MESSAGE_MAX_BYTES = 64 * MEGABYTE

/**
 * Start of a message that holds rows, up to them, as the server writes it.
 */
const ROWS_START = /^\{"type":"(rows|resumed_rows)","query":(\d+),"rows":/

/**
 * Parses a message received from the server; the rows of a result by their
 * own reader (`rowsText.ts`).
 *
 * A message that is not JSON returns `null` instead of throwing: thrown in the
 * WebSocket listener, the error would leave the session silent.
 *
 * @param data Text of the message.
 */
export function parseMessage(data: string): ServerMessage | null {
  const start = ROWS_START.exec(data)
  const read = start === null ? null : readRows(data, start[0].length)
  if (start !== null && read !== null && read.end === data.length - 1) {
    return {
      type: start[1] as 'rows' | 'resumed_rows',
      query: Number(start[2]),
      rows: read.rows,
    }
  }
  try {
    return JSON.parse(data) as ServerMessage
  } catch {
    return null
  }
}

/**
 * Encoder of `utf8Length`.
 */
const UTF8_ENCODER = new TextEncoder()

/**
 * Buffer that `utf8Length` encodes into, a piece of the text at a time: it
 * keeps its size, whatever the size of a message.
 */
const UTF8_BUFFER = new Uint8Array(64 * 1024)

/**
 * Code units of a piece of text: each one takes at most 3 bytes in UTF-8 (a
 * surrogate pair, 2 units, takes 4), so that a piece always fits in the buffer.
 */
const UTF8_PIECE = Math.floor(UTF8_BUFFER.length / 3)

/**
 * Size in bytes of a text encoded in UTF-8, as it goes over the WebSocket.
 *
 * The browser encodes the text (`TextEncoder.encodeInto`), piece by piece,
 * into a buffer of a fixed size. Over a reception of 1 million rows, a loop
 * over the characters in JavaScript took 1.7 s of the main thread, the
 * encoder 0.7 s, and the scripts of the page run 0.35 to 0.70 s less
 * (`docs/reference/PERFORMANCES.md`, chapter 12).
 *
 * @param text Text of the message.
 */
export function utf8Length(text: string): number {
  let bytes = 0
  for (let start = 0; start < text.length;) {
    let end = Math.min(text.length, start + UTF8_PIECE)
    const last = text.charCodeAt(end - 1)
    // A piece does not end between the two halves of a surrogate pair: apart,
    // each half would be encoded as a replacement character, of 3 bytes.
    if (end < text.length && last >= 0xd800 && last < 0xdc00) {
      end--
    }
    bytes += UTF8_ENCODER.encodeInto(text.substring(start, end), UTF8_BUFFER).written
    start = end
  }
  return bytes
}

/**
 * Where the cells of a session of a notebook run: a connection, or the
 * results of the notebook, in its file.
 */
export type NotebookSource = number | 'results'

/**
 * What a session belongs to: an editor, or a notebook, which has one for each
 * source of its cells.
 */
export type SessionPlace = { editorId: number } | { notebookId: number; source: NotebookSource }

/**
 * Builds the WebSocket address of a session, on the page's host.
 *
 * @param place Editor, or notebook and source, of the session.
 * @param location Address of the page.
 * @param namespace
 *     Namespace to open a new session on, in place of the connection's
 *     (`[]`: none); ignored by a session still open, which the WebSocket
 *     reattaches to.
 */
export function sessionUrl(place: SessionPlace, location: Location, namespace?: Namespace): string {
  const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:'
  const query =
    namespace === undefined
      ? ''
      : `?${new URLSearchParams({ namespace: JSON.stringify(namespace) })}`
  const path =
    'editorId' in place
      ? `editors/${place.editorId}/session`
      : `notebooks/${place.notebookId}/sessions/${place.source}`
  return `${protocol}//${location.host}/api/${path}${query}`
}

/**
 * Result tabs saved with a document, read when its session opens.
 */
export interface SavedTabs {
  /**
   * Reading of the saved tabs, without their rows.
   */
  load: () => Promise<ResultTab[]>
  /**
   * Reading of a chunk of the saved rows of a tab, by its id and its rank.
   */
  loadChunk: (tab: number, position: number) => Promise<Cell[][]>
  /**
   * Id of the tab shown, whose rows are read first.
   */
  shown: () => number | undefined
}

/**
 * Opens a query session, that of an editor on its connection or that of the
 * cells of a notebook on one of theirs: for an editor, the list of the
 * saved tabs first, then the WebSocket, which reattaches to the server's
 * session if it is still open, while the rows of the saved tabs are read in
 * the background, chunk by chunk.
 *
 * The WebSocket closes when the component that opened it disappears; the
 * server's session stays open for the delay set on the connection. A
 * closed session opens again on demand (`reopen`), and when a query runs or
 * a tab is refreshed: the run waits for the new session to be ready.
 *
 * @param place What the session belongs to.
 * @param saved
 *     Result tabs saved with the document; `null` for a notebook, which reads
 *     the results of its cells itself.
 * @param namespace
 *     Namespace to open a new session on, in place of the connection's (see
 *     `sessionUrl`); the first opening only: a session opened again opens
 *     on the last current namespace of the editor, which the server saved.
 * @returns
 *     The reactive state of the session, and the functions to run queries,
 *     reopen and close the session.
 */
export function useQuerySession(
  place: SessionPlace,
  saved: SavedTabs | null,
  namespace?: Namespace,
) {
  const state = reactive(initialState())

  /**
   * WebSocket of the session, opened once the saved tabs are read.
   */
  let socket: WebSocket | null = null

  /**
   * Has the session been closed (component gone)?
   */
  let closed = false

  /**
   * Namespace of the first opening, forgotten once the WebSocket is opened.
   */
  let opening = namespace

  /**
   * Run asked while the session was closed, with its arguments: sent once
   * the session opened again is ready, dropped if it closes before.
   */
  let waitingRun: Parameters<typeof run> | null = null

  /**
   * Messages received, not applied yet, with their instant of reception and
   * their size in bytes.
   */
  let pending: [SessionMessage, number, number][] = []

  /**
   * Deferred application of the pending messages, absent if nothing waits.
   */
  let flushTimer: ReturnType<typeof setTimeout> | undefined

  /**
   * Applies all the pending messages at once: the interface is redrawn only
   * once for all the row batches received in the meantime.
   */
  function flush(): void {
    flushTimer = undefined
    const messages = pending
    pending = []
    for (const [message, receivedAt, bytes] of messages) {
      applyMessage(state, message, receivedAt, bytes)
      if (message.type === 'columns') {
        const result = tabOf(state, message.query)?.result
        if (result) {
          // Rows outside Vue's reactivity: only `rowCount` signals their arrival.
          result.rows = markRaw([])
        }
      }
    }
    startWaitingRun()
    startQueuedRefresh()
  }

  /**
   * Keeps a message for the next application of the pending messages.
   *
   * @param message Message received.
   * @param bytes Its size in bytes, counted in the volume of its query.
   */
  function receive(message: SessionMessage, bytes: number): void {
    pending.push([message, performance.now(), bytes])
    flushTimer ??= setTimeout(flush, FLUSH_DELAY)
  }

  /**
   * Opens the WebSocket of the session.
   */
  function connect(): void {
    if (closed) {
      return
    }
    socket = new WebSocket(sessionUrl(place, window.location, opening))
    opening = undefined
    socket.addEventListener('message', (event: MessageEvent<string>) => {
      const message = parseMessage(event.data)
      if (message === null) {
        state.error = plain(i18n.global.t('errors.unreadable_message'))
        return
      }
      receive(message, utf8Length(event.data))
    })
    socket.addEventListener('close', () => {
      clearTimeout(flushTimer)
      flush()
      state.status = 'closed'
      state.transaction = 'none'
      // The refreshes will not end: the tabs get their result back. A run
      // waiting for a reopened session that failed to open is dropped.
      state.refreshQueue = []
      waitingRun = null
      for (const tab of state.tabs) {
        endRefresh(tab, null)
      }
    })
  }

  /**
   * Reads the list of the saved tabs, and shows them, without their rows.
   *
   * @returns The readings of their chunks, in the order of the tabs.
   */
  async function readSaved(): Promise<ChunkReading[]> {
    const tabs = saved === null ? [] : await saved.load()
    if (closed) {
      return []
    }
    state.tabs = tabs.map(awaitingTab)
    // The tabs as the state holds them: the rows read find them there.
    return tabs.flatMap((tab, index) =>
      tab.chunks > 0 ? [{ tab: state.tabs[index]!, chunks: tab.chunks, next: 0 }] : [],
    )
  }

  /**
   * Reads the rows of the saved tabs, a chunk at a time, the tab shown first
   * (`nextReading`), until they are all read or the session is closed. A
   * failure ends the reading of its tab, cut short; the others go on.
   *
   * @param readings Readings of the saved tabs.
   */
  async function readChunks(readings: ChunkReading[]): Promise<void> {
    for (
      let reading = nextReading(state.tabs, readings, saved?.shown());
      reading !== undefined && saved !== null && !closed;
      reading = nextReading(state.tabs, readings, saved.shown())
    ) {
      const { tab } = reading
      const position = reading.next++
      try {
        const rows = await saved.loadChunk(tab.id, position)
        receive(
          { type: 'saved_rows', tab, rows, last: reading.next === reading.chunks, cut: false },
          0,
        )
      } catch (failure) {
        reading.next = reading.chunks
        // A tab closed meanwhile may no longer exist on the server.
        if (state.tabs.includes(tab)) {
          state.error = errorMessage(failure)
          receive({ type: 'saved_rows', tab, rows: [], last: true, cut: true }, 0)
        }
      }
    }
  }

  // The list of the saved tabs first: the batch resumed by the WebSocket
  // finds its tabs among them. Their rows follow, while the session opens.
  state.loading = true
  readSaved()
    .catch((failure: unknown) => {
      state.error = errorMessage(failure)
      return []
    })
    .then((readings) => {
      state.loading = false
      connect()
      return readChunks(readings)
    })

  /**
   * Opens the session again once it is closed ("Reconnecter", or a run on
   * the closed session): a new WebSocket, which the server opens on the last
   * current database of the editor. The tabs stay as they are.
   */
  function reopen(): void {
    if (closed || state.status !== 'closed') {
      return
    }
    state.status = 'connecting'
    state.error = null
    connect()
  }

  /**
   * Sends the editor's text, if the session is ready. On a closed session,
   * the session opens again first, and the run waits for it.
   *
   * @param sql Whole text of the editor.
   * @param target
   *     Queries to run: the one under the cursor, those of the selection (or
   *     only its text), or, by default, all of them, in parallel.
   * @param rowLimit Row limit; when absent, the one of the settings applies.
   */
  function run(sql: string, target: RunTarget = {}, rowLimit?: number): void {
    if (state.status === 'closed') {
      waitingRun = [sql, target, rowLimit]
      reopen()
      return
    }
    if (state.status !== 'ready') {
      return
    }
    const request = JSON.stringify({
      type: 'run',
      sql,
      cursor: target.cursor,
      selection: target.selection,
      exact: target.exact,
      row_limit: rowLimit,
      cell: target.cell,
    } satisfies ClientMessage)
    const bytes = utf8Length(request)
    if (bytes > MESSAGE_MAX_BYTES) {
      state.error = plain(
        i18n.global.t('errors.text_too_large_to_run', {
          size: megabytes(bytes),
          max: megabytes(MESSAGE_MAX_BYTES),
        }),
      )
      return
    }
    startBatch(state)
    socket?.send(request)
  }

  /**
   * Changes the session's current namespace, like `USE`, without a result
   * tab. During a batch, the change waits for its end. A failure arrives as a
   * session error.
   *
   * @param namespace Path of the namespace, the outermost level first.
   */
  function changeNamespace(namespace: Namespace): void {
    if (state.status === 'ready' || state.status === 'running') {
      send({ type: 'use', namespace })
    }
  }

  /**
   * Copies a database of the session into a new file (`backup`); the
   * server answers `backed_up`, or a session error.
   *
   * @param alias Alias of the database.
   * @param location Location of the file, as typed.
   */
  function backupDatabase(alias: string, location: string): void {
    if (state.status === 'ready') {
      send({ type: 'backup', alias, location })
    }
  }

  /**
   * Attaches a database to the session (`attach`), and with `save` to the
   * connection too; the server answers with the databases of the session,
   * or a session error.
   *
   * @param alias Alias of the database.
   * @param location Location of the database, as typed, or `:memory:`.
   * @param save Is it also added to the connection?
   */
  function attachDatabase(alias: string, location: string, save: boolean): void {
    if (state.status === 'ready') {
      send({ type: 'attach', alias, location, save })
    }
  }

  /**
   * Detaches a database from the session (`detach`); the server answers
   * with the databases left, or a session error.
   *
   * @param alias Alias of the database.
   */
  function detachDatabase(alias: string): void {
    if (state.status === 'ready') {
      send({ type: 'detach', alias })
    }
  }

  /**
   * Stops all the running queries: they end with a "query interrupted"
   * error, and those waiting for their turn do not start. A stopped refresh
   * gives its tab back as it was; the waiting refreshes are cancelled.
   */
  function cancel(): void {
    if (state.status === 'running') {
      state.refreshQueue = []
      for (const tab of state.tabs) {
        if (tab.previous) {
          tab.previous.stopped = true
        }
      }
      send({ type: 'cancel' })
    }
  }

  /**
   * Refreshes a tab: its query runs again, right away if the session is
   * ready, otherwise at the end of the running batch, or once a closed
   * session, which opens again, is ready.
   *
   * @param tab Tab to refresh.
   */
  function refresh(tab: QueryTab): void {
    if (refreshState(state, tab) !== 'idle') {
      return
    }
    if (state.status === 'ready') {
      runRefresh(tab)
      return
    }
    state.refreshQueue.push(tab.id)
    reopen()
  }

  /**
   * Stops a tab's refresh, or cancels it while it waits: the tab keeps its
   * result as it was.
   *
   * @param tab Refreshed tab.
   */
  function stopRefresh(tab: QueryTab): void {
    state.refreshQueue = state.refreshQueue.filter((id) => id !== tab.id)
    if (tab.previous && tab.batch === state.batch && state.status === 'running') {
      tab.previous.stopped = true
      send({ type: 'cancel_query', query: tab.query })
    }
  }

  /**
   * Sends the refresh of a tab: its query alone, in the tab.
   *
   * @param tab Tab to refresh.
   */
  function runRefresh(tab: QueryTab): void {
    startRefresh(state, tab)
    send({ type: 'run', sql: tab.sql, tab: tab.id })
  }

  /**
   * Sends the run asked while the session was closed, once the session
   * opened again is ready.
   */
  function startWaitingRun(): void {
    if (state.status === 'ready' && waitingRun !== null) {
      const [sql, target, rowLimit] = waitingRun
      waitingRun = null
      run(sql, target, rowLimit)
    }
  }

  /**
   * Starts the next waiting refresh, once the session is ready again.
   */
  function startQueuedRefresh(): void {
    while (state.status === 'ready' && state.refreshQueue.length > 0) {
      const id = state.refreshQueue.shift()
      const tab = state.tabs.find((item) => item.id === id)
      if (tab) {
        runRefresh(tab)
      }
    }
  }

  /**
   * Stops the query of a tab, while it runs or waits for its turn: it ends
   * stopped (`interrupted`), with the rows received so far; the other
   * queries of a read batch go on. A refreshed tab takes back its result,
   * as `stopRefresh` does.
   *
   * @param tab Tab of the query.
   */
  function stopQuery(tab: QueryTab): void {
    if (tab.previous) {
      stopRefresh(tab)
    } else if (stoppable(state, tab)) {
      send({ type: 'cancel_query', query: tab.query })
    }
  }

  /**
   * Closes a tab. If its query is still running (current batch), it is
   * stopped; its last messages no longer find a tab and are ignored.
   *
   * @param id Id of the tab.
   */
  function closeTab(id: number): void {
    const tab = removeTab(state, id)
    if (tab && stoppable(state, tab)) {
      send({ type: 'cancel_query', query: tab.query })
    }
  }

  /**
   * Sends a message to the server.
   *
   * @param message Message of the client.
   */
  function send(message: ClientMessage): void {
    socket?.send(JSON.stringify(message))
  }

  /**
   * Closes the WebSocket of the session.
   */
  function close(): void {
    closed = true
    socket?.close()
  }

  onScopeDispose(close)

  return {
    state,
    run,
    reopen,
    changeNamespace,
    backupDatabase,
    attachDatabase,
    detachDatabase,
    cancel,
    refresh,
    stopRefresh,
    stopQuery,
    closeTab,
    close,
  }
}
