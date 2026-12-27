//! Registry of the open query sessions: one per editor, and in a notebook one
//! per connection its cells use, and one on its results.
//!
//! An editor's session outlives its WebSocket (`session_relay.rs`): the
//! registry finds it again when the page comes back, to reattach the new
//! WebSocket to it instead of opening another connection to the target
//! server.
//!
//! - A WebSocket arrives for an editor: if its session is open, on the same
//!   connection, it reattaches to it; otherwise a session opens (the one on
//!   another connection is stopped).
//! - A session without a WebSocket stops by itself after the delay set on its
//!   connection, and then leaves the registry.
//! - Closing the editor, editing or deleting its connection stops the session
//!   at once, like closing the session itself ("Déconnecter" of the object
//!   navigator).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use axum::extract::ws::WebSocket;

use prisme_connectors::api::{Engine, OpenOptions, Target};
use prisme_connectors::drivers;

use crate::query_session::Shared;
use crate::session_relay::SessionHandle;

/// Open editor sessions.
#[derive(Default)]
pub(crate) struct Sessions {
    /// Open session of each place of a document.
    entries: Mutex<HashMap<Place, Entry>>,
    /// Number of the next session opened.
    next_id: AtomicU64,
}

/// Place of a session: an editor has one, whatever its connection, a
/// notebook one per connection its cells use, and one on its results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Place {
    /// That of the editor of this id.
    Editor(i64),
    /// That of the cells of the notebook on the connection.
    Notebook {
        /// Id of the notebook.
        id: i64,
        /// Connection of the cells, `None` for those that read the results of
        /// the notebook.
        connection_id: Option<i64>,
    },
}

impl Place {
    /// Id of its document.
    fn document_id(self) -> i64 {
        match self {
            Self::Editor(id) | Self::Notebook { id, .. } => id,
        }
    }
}

/// Open session of a document.
struct Entry {
    /// Number of the session, so that an ended session does not remove from
    /// the registry the one that replaced it.
    id: u64,
    /// Connection of the session, `None` on the results of a notebook.
    connection_id: Option<i64>,
    /// Resources of the session, shared with the navigator and the exports
    /// of the editor.
    shared: Arc<Shared>,
    /// Access to the session.
    handle: SessionHandle,
}

/// Key of the resources the sessions of the saved connection
/// `connection_id` share (`OpenOptions::source_key`).
pub(crate) fn source_key(connection_id: i64) -> String {
    format!("connection-{connection_id}")
}

impl Sessions {
    /// Reattaches `socket` to the session of `place` if it is open
    /// on connection `connection_id`, otherwise opens one of resources
    /// `shared` with `open`, which receives the WebSocket and the function to
    /// call at the end of the session.
    pub(crate) fn attach(
        self: &Arc<Self>,
        place: Place,
        connection_id: Option<i64>,
        shared: Arc<Shared>,
        socket: WebSocket,
        open: impl FnOnce(WebSocket, Box<dyn FnOnce() + Send + Sync>) -> SessionHandle,
    ) {
        let mut entries = self.lock();
        let mut socket = socket;
        if let Some(entry) = entries.remove(&place) {
            if entry.connection_id == connection_id {
                match entry.handle.attach(socket) {
                    Ok(()) => {
                        entries.insert(place, entry);
                        return;
                    }
                    // Session ended in the meantime: another one opens.
                    Err(returned) => socket = *returned,
                }
            } else {
                entry.handle.stop();
            }
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let registry = Arc::downgrade(self);
        let on_end = Box::new(move || forget(&registry, place, id));
        let handle = open(socket, on_end);
        entries.insert(
            place,
            Entry {
                id,
                connection_id,
                shared,
                handle,
            },
        );
    }

    /// `target` and `options` of a connection that reads for the editor
    /// `editor_id` on connection `connection_id`: on the databases of the
    /// session of that editor, sharing its databases in memory, when it is
    /// open on that connection; as they are otherwise.
    ///
    /// With an engine whose connections share a mode
    /// (`Capabilities::shared_mode`), it opens in that of the sessions open
    /// on the connection, or without one in that of the next session,
    /// `read_only_sessions`, the setting of the user.
    pub(crate) fn for_editor(
        &self,
        editor_id: Option<i64>,
        connection_id: i64,
        target: Target,
        options: OpenOptions,
        read_only_sessions: bool,
    ) -> (Target, OpenOptions) {
        let read_only = self
            .shared_mode(target.engine, Some(connection_id), read_only_sessions)
            .unwrap_or(options.read_only);
        let shared = editor_id.and_then(|editor_id| {
            self.lock()
                .get(&Place::Editor(editor_id))
                .filter(|entry| entry.connection_id == Some(connection_id))
                .map(|entry| Arc::clone(&entry.shared))
        });
        let options = OpenOptions {
            source_key: Some(source_key(connection_id)),
            read_only,
            ..options
        };
        match shared {
            Some(shared) => (shared.target(&target), shared.options(options)),
            None => (target, options),
        }
    }

    /// How to test a source of `engine` with typed settings, those of the saved
    /// connection `saved_id` changed, or of a new one: in the mode of the
    /// sessions, which hold its files, but sharing nothing else with them, as
    /// the settings are others.
    pub(crate) fn for_typed(
        &self,
        engine: Engine,
        saved_id: Option<i64>,
        read_only_sessions: bool,
    ) -> OpenOptions {
        OpenOptions {
            read_only: self
                .shared_mode(engine, saved_id, read_only_sessions)
                .unwrap_or_default(),
            ..OpenOptions::default()
        }
    }

    /// Is a connection of `engine` read-only, for an engine whose connections
    /// share a mode (`Capabilities::shared_mode`): that of the sessions open
    /// on `connection_id`, else that of the next one, `read_only_sessions`.
    /// `None` for another engine.
    fn shared_mode(
        &self,
        engine: Engine,
        connection_id: Option<i64>,
        read_only_sessions: bool,
    ) -> Option<bool> {
        drivers::of(engine).capabilities().shared_mode.then(|| {
            connection_id
                .and_then(|id| self.read_only(id))
                .unwrap_or(read_only_sessions)
        })
    }

    /// Are the sessions open on connection `connection_id` read-only? `None`
    /// without any.
    fn read_only(&self, connection_id: i64) -> Option<bool> {
        self.lock()
            .values()
            .find(|entry| entry.connection_id == Some(connection_id))
            .map(|entry| entry.shared.read_only())
    }

    /// Stops the sessions of the document `id`, if it has some.
    pub(crate) fn stop_document(&self, id: i64) {
        self.stop(|place, _| place.document_id() == id);
    }

    /// Stops the sessions open on connection `connection_id`.
    pub(crate) fn stop_connection(&self, connection_id: i64) {
        self.stop(|_, entry| entry.connection_id == Some(connection_id));
    }

    /// Stops the sessions that `ends` designates.
    fn stop(&self, ends: impl Fn(Place, &Entry) -> bool) {
        self.lock().retain(|place, entry| {
            let kept = !ends(*place, entry);
            if !kept {
                entry.handle.stop();
            }
            kept
        });
    }

    /// Locks the registry; a poisoned lock is taken over as is (the registry
    /// stays consistent: each change fits in a single operation).
    fn lock(&self) -> MutexGuard<'_, HashMap<Place, Entry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Removes from the registry the session `id` of `place`, which is
/// stopping, unless it was already replaced.
fn forget(registry: &Weak<Sessions>, place: Place, id: u64) {
    let Some(registry) = registry.upgrade() else {
        return;
    };
    let mut entries = registry.lock();
    if entries.get(&place).is_some_and(|entry| entry.id == id) {
        entries.remove(&place);
    }
}
