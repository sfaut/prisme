//! Query session on a saved connection, over a WebSocket.
//!
//! A session keeps a connection open to the target server, on which its
//! transactions live. It outlives its WebSocket: after a disconnection (page reloaded,
//! browser closed), it stays open for the delay set on the connection, and a
//! new WebSocket reattaches to it (`session_relay.rs`, `sessions.rs`). The
//! client sends the editor's whole text; the session splits it into queries
//! (`splitter` crate) and runs:
//!
//! - with a cursor (Ctrl+Enter): the query under the cursor, on the session's
//!   connection;
//! - without a cursor (Ctrl+Shift+Enter): all the queries in parallel, each on
//!   its own connection, opened on the session's current database. A query
//!   that changes the state of its connection (`USE`, `SET`) therefore has no
//!   effect on the others, nor on the session;
//! - with `exact` and a selection ("Exécuter précisément"): only the selected
//!   text, cut out of the queries it touches, run like the previous ones.
//!
//! Results arrive streamed, in batches of rows, never loaded whole in memory.
//! Each message of a result carries the number of its query (`query`): the
//! messages of parallel queries interleave.
//!
//! Protocol, as JSON text:
//!
//! ```text
//! server → client  {"type": "ready", "server": {"flavor": "mariadb", "version": "11.3.2-MariaDB", "ansi_quotes": false}, "namespace": ["xlist"]}
//! client → server  {"type": "run", "sql": "SELECT 1; SELECT 2", "cursor": 3, "row_limit": 2000}   cursor and row_limit optional
//! client → server  {"type": "run", "sql": "SELECT 1", "tab": 12}       refreshes the saved result tab 12 with its query
//! client → server  {"type": "run", "sql": "SELECT 1 FROM t WHERE x", "selection": [{"start": 0, "end": 15}], "exact": true}   runs "SELECT 1 FROM t"
//! client → server  {"type": "cancel"}                                  stops all the running queries
//! client → server  {"type": "cancel_query", "query": 2}                stops a single query of the running batch
//! client → server  {"type": "use", "namespace": ["xlist"]}            changes the session's current namespace
//! server → client  {"type": "namespace", "namespace": ["xlist"]}      answer to use: the current namespace
//! server → client  {"type": "batch", "queries": [{"query": 0, "sql": "SELECT 1", "start": 0, "end": 9}]}
//! server → client  {"type": "started", "query": 0}                  the query starts (in parallel, it may wait for its turn)
//! server → client  {"type": "columns", "query": 0, "columns": ["1"], "types": [{"family": "integer", "name": "INT"}], "sql": "SELECT 1 LIMIT 1001", "limit": "added", "expected_rows": 1000, "execution_us": 830, "executed_at": 1792500000000}
//! server → client  {"type": "rows", "query": 0, "rows": [["1"]]}       as many batches as needed
//! server → client  {"type": "done", "query": 0, "row_count": 1, "truncated": false, "verb": "other", "outcome": {"affected": 0}, "elapsed_ms": 2, "namespace": ["xlist"]}
//! server → client  {"type": "error", "query": 0, "message": "..."}     instead of the rest, on failure
//! server → client  {"type": "batch_done"}                               all the queries have ended
//! server → client  {"type": "resume", "running": true, "queries": [...]}  on reattaching: the last batch, where it stands
//! server → client  {"type": "resumed_rows", "query": 0, "rows": [["1"]]}  after resume: the rows received so far, in chunks
//! ```
//!
//! A WebSocket that reattaches to a session receives `ready`, with the
//! current database, then `resume` for the session of an editor that has
//! already run a batch: each query of the last batch with its tab, its state
//! and the number of rows received so far. These rows follow in
//! `resumed_rows` messages, a saved chunk each (`recorder.rs`), then the next
//! messages continue this batch.
//!
//! `cancel` interrupts the running queries (`KILL QUERY` on each of their
//! connections) and prevents those waiting for their turn from starting: each
//! one ends with a "query interrupted" error. `cancel_query` does the same for
//! a single query of the batch (the interface sends it when its tab is
//! closed). The session reads the client's messages while running, to receive
//! these stops in time.
//!
//! An error that concerns no query (invalid message, connection to the target
//! server impossible) has `"query": null`. `namespace` is the session's current
//! namespace, from the outermost level to the innermost one (for MySQL, the
//! database of `SELECT DATABASE()`, `[]` if none): that of the saved
//! connection at first, then the one chosen by `USE`.
//!
//! A message of the client holds 64 MB at most, in a single frame
//! (`MESSAGE_MAX_BYTES`): a browser sends a message in one frame, and the
//! frames of `tungstenite` hold 16,777,216 bytes by default, which would
//! close the session on the run of a larger text.
//!
//! The row limit follows `docs/roadmaps/V1.md`, section 2.3: the request's
//! `row_limit`, otherwise the user's setting. Until the write switches exist,
//! writes and queries that cannot be parsed are refused (`docs/roadmaps/V1.md`,
//! section 2.4).

mod cancellation;
mod execution;
mod limits;
mod outbox;
pub(crate) mod protocol;
mod session;
mod shared;
mod temporary_tables;
#[cfg(test)]
mod tests;

pub(crate) use cancellation::Cancellation;
pub(crate) use limits::limit_error;
pub(crate) use protocol::{ClientMessage, LimitReport, ServerMessage, SessionRequest};

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::extract::ws::{WebSocket, WebSocketUpgrade};

use prisme_connectors::api::{Namespace, OpenOptions, Target};
use prisme_connectors::drivers;
use tokio::sync::{mpsc, watch};
use tracing::Instrument;

use crate::api::AppState;
use crate::recorder::Recorder;
use crate::session_relay::{Relay, SessionHandle};

use outbox::Outbox;
use session::serve;
pub(crate) use shared::Shared;

/// Largest message of a session, and largest frame, in bytes: the run
/// request of an editor's whole text, whose largest saved text
/// (`settings::EDITOR_MAX_MEGABYTES`, 50 MB) it holds with room for its
/// escaping in JSON.
pub(crate) const MESSAGE_MAX_BYTES: usize = 64 * crate::settings::MEGABYTE;

/// WebSocket of a session, its messages and frames up to
/// `MESSAGE_MAX_BYTES`.
pub(crate) fn sized(upgrade: WebSocketUpgrade) -> WebSocketUpgrade {
    upgrade
        .max_message_size(MESSAGE_MAX_BYTES)
        .max_frame_size(MESSAGE_MAX_BYTES)
}

/// The source of a session, and how its connections open on it: read-only
/// or not, on the namespace chosen for the session, else on the one of its
/// settings, and sharing the resources of the session (its databases in
/// memory, the databases attached to its connection).
#[derive(Clone)]
pub(crate) struct Source {
    /// Settings of the source.
    pub(crate) target: Target,
    /// Options of the session's connection; those of its parallel queries
    /// follow, on the session's current namespace.
    pub(crate) options: OpenOptions,
    /// Resources of the session, shared by its connections.
    pub(crate) shared: Arc<Shared>,
    /// Saved connection of the source, `None` for the results of a notebook.
    pub(crate) connection_id: Option<i64>,
}

/// Number of the last session opened, which names its resources.
static SESSIONS: AtomicU64 = AtomicU64::new(0);

impl Source {
    /// Source of a session on `target`, of the saved connection
    /// `connection_id` (`None` for the results of a notebook), opened as the
    /// settings of its user ask (`opening`: read-only or not, time zone,
    /// `settings::Settings::open_options`), on `namespace` when the engine changes namespaces (`USE`), else on the
    /// namespace of its settings. The session gets a key of its own, that
    /// its parallel connections share (`OpenOptions::session_key`).
    pub(crate) fn new(
        connection_id: Option<i64>,
        target: Target,
        opening: OpenOptions,
        namespace: Option<Namespace>,
    ) -> Self {
        let switches = drivers::of(target.engine).capabilities().switch_namespace;
        let number = SESSIONS.fetch_add(1, Ordering::Relaxed) + 1;
        let shared = Shared::new(format!("session-{number}"), opening.read_only);
        Self {
            target,
            options: shared.options(OpenOptions {
                namespace: namespace.filter(|_| switches),
                source_key: connection_id.map(crate::sessions::source_key),
                ..opening
            }),
            shared: Arc::new(shared),
            connection_id,
        }
    }

    /// Does the engine of the source change namespaces?
    pub(crate) fn switches_namespace(&self) -> bool {
        drivers::of(self.target.engine)
            .capabilities()
            .switch_namespace
    }
}

/// Number of messages waiting to be sent beyond which reading the results waits.
const OUTBOX_SIZE: usize = 64;

/// Opens a session on `source`, attached to the WebSocket `socket`, and
/// returns what is needed to reattach another WebSocket to it or to stop it.
///
/// Two tasks share the session: one runs the client's requests (`serve`), the
/// other relays the messages to the current WebSocket and, for an editor's
/// session, saves them (`session_relay.rs`). Both run in the current span,
/// that of the session in the log of the API (`api_log.rs`). Without an
/// attached WebSocket for `keep_alive`, the session stops; `on_end` is then
/// called.
pub(crate) fn start(
    socket: WebSocket,
    state: AppState,
    user_id: i64,
    source: Source,
    recorder: Option<Recorder>,
    keep_alive: Duration,
    on_end: Box<dyn FnOnce() + Send + Sync>,
) -> SessionHandle {
    let (sender, messages) = mpsc::channel(OUTBOX_SIZE);
    let (request_sender, requests) = mpsc::channel(1);
    let (stop_sender, stop) = watch::channel(false);
    let (commands, command_receiver) = mpsc::unbounded_channel();
    let cancellation = Arc::new(Cancellation::default());
    let relay = Relay {
        messages,
        commands: command_receiver,
        requests: request_sender,
        outbox: sender.downgrade(),
        cancellation: Arc::clone(&cancellation),
        recorder,
        stop: stop_sender,
        keep_alive,
        on_end: Some(on_end),
    };
    tokio::spawn(
        serve(
            Outbox { sender },
            requests,
            stop,
            state,
            user_id,
            source,
            cancellation,
        )
        .in_current_span(),
    );
    tokio::spawn(relay.run(socket).in_current_span());
    SessionHandle::new(commands)
}
