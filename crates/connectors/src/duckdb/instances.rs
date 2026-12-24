//! Registry of the DuckDB instances: one per key and mode, shared by the
//! connections opened under that key (`docs/roadmaps/DUCKDB.md`, decision 8).
//! The key of an instance whose main database is a file is that file, as
//! one instance of the process holds a file; that of a database in memory
//! is the key of its source, shared by its editors
//! (`OpenOptions::source_key`), else that of its session.
//!
//! An instance of DuckDB holds its databases, those in memory included, its
//! limit of memory and its threads; its connections see its databases and
//! their writes. Two instances of one process cannot open the same file for
//! writing (`docs/reference/SQL-COMPARISON.md`, section 7): the connections
//! that share a key share an instance instead, the key given by the server
//! (`OpenOptions::source_key`, else `OpenOptions::session_key`, else one of
//! the connection alone). The mode
//! is part of the key, as a read-only instance (`access_mode = READ_ONLY`)
//! refuses every write.
//!
//! Every instance belongs to the one environment of the process. The
//! registry keeps only a weak reference to each instance: an instance lives
//! while a session holds it, and the library closes its databases with it.
//!
//! The sessions of an instance restrict it one at a time (`Shared::
//! restriction`): two sessions opened together would both find its external
//! access on, and the second would set its folders once the first had
//! turned it off, which DuckDB refuses. A restricted instance keeps the list
//! of its extensions, read before its restriction (`Shared::
//! keep_extensions`, `extensions.rs`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use duckdb_neo::Result;
use duckdb_neo::connection::Connection;
use duckdb_neo::environment::Environment;
use duckdb_neo::instance::Instance;

use crate::api::ExtensionInfo;

/// The environment of the instances of the process, created with the first
/// one.
static ENVIRONMENT: LazyLock<Result<Environment>> = LazyLock::new(Environment::new);

/// Key of an instance: the key of its sessions, and its mode.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    /// The file of the main database, or the key of the source or of the
    /// session of a database in memory (`OpenOptions::source_key`,
    /// `OpenOptions::session_key`).
    session: String,
    /// Is the instance read-only?
    read_only: bool,
}

/// An instance shared by the sessions of its key.
pub(super) struct Shared {
    /// The instance.
    pub(super) instance: Instance,
    /// Held by the session that restricts the instance, from the reading of
    /// its external access to its last setting.
    restriction: Mutex<()>,
    /// Its extensions, read before its restriction; unset while it is not
    /// restricted.
    extensions: OnceLock<Vec<ExtensionInfo>>,
}

impl Shared {
    /// Shares `instance`.
    pub(super) fn new(instance: Instance) -> Self {
        Self {
            instance,
            restriction: Mutex::new(()),
            extensions: OnceLock::new(),
        }
    }

    /// Keeps `extensions`, the list of the extensions of the instance read
    /// before its restriction; a list already kept stays.
    pub(super) fn keep_extensions(&self, extensions: Vec<ExtensionInfo>) {
        let _ = self.extensions.set(extensions);
    }

    /// Extensions kept at the restriction of the instance, `None` if it is
    /// not restricted.
    pub(super) fn kept_extensions(&self) -> Option<Vec<ExtensionInfo>> {
        self.extensions.get().cloned()
    }

    /// Waits for the sessions restricting the instance, then holds its
    /// restriction until the guard is dropped.
    pub(super) fn restriction(&self) -> MutexGuard<'_, ()> {
        self.restriction
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Instances open, by key.
static INSTANCES: LazyLock<Mutex<HashMap<Key, Weak<Shared>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The environment of the process.
///
/// # Errors
///
/// Fails if the library could not create it.
pub(super) fn environment() -> Result<&'static Environment> {
    ENVIRONMENT.as_ref().map_err(Clone::clone)
}

/// The instance of `key` in its mode, opened by `open` when none is open,
/// and a connection to it. The registry stays locked while `open` runs, so
/// that two sessions of one key never open two instances.
///
/// # Errors
///
/// Fails with the error of `open`, or if the library cannot open a
/// connection to the instance.
pub(super) fn connect(
    key: &str,
    read_only: bool,
    open: impl FnOnce(&Environment) -> Result<Instance>,
) -> Result<(Arc<Shared>, Connection)> {
    let key = Key {
        session: key.to_string(),
        read_only,
    };
    let mut instances = INSTANCES.lock().unwrap_or_else(PoisonError::into_inner);
    instances.retain(|_, instance| instance.strong_count() > 0);
    let instance = match instances.get(&key).and_then(Weak::upgrade) {
        Some(instance) => instance,
        None => {
            let instance = Arc::new(Shared::new(open(environment()?)?));
            instances.insert(key, Arc::downgrade(&instance));
            instance
        }
    };
    let connection = instance.instance.connect()?;
    Ok((instance, connection))
}

#[cfg(test)]
mod tests {
    use duckdb_neo::Parameters;
    use duckdb_neo::environment::StorageLocation;

    use super::*;

    fn in_memory(environment: &Environment) -> Result<Instance> {
        environment.open(StorageLocation::InMemory)
    }

    #[test]
    fn shares_the_instance_of_a_key_and_mode() {
        let (first, writer) = connect("shared", false, in_memory).unwrap();
        writer
            .execute("CREATE TABLE seen (a INTEGER)", Parameters::None)
            .unwrap();
        let (second, reader) = connect("shared", false, |_| panic!("opened twice")).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        reader
            .execute("SELECT * FROM seen", Parameters::None)
            .unwrap();
    }

    #[test]
    fn opens_an_instance_per_mode() {
        let (writer, _) = connect("modes", false, in_memory).unwrap();
        let (reader, _) = connect("modes", true, in_memory).unwrap();
        assert!(!Arc::ptr_eq(&writer, &reader));
    }

    #[test]
    fn opens_again_once_the_instance_is_gone() {
        let (instance, connection) = connect("gone", false, in_memory).unwrap();
        drop(connection);
        drop(instance);
        let mut opened = false;
        connect("gone", false, |environment| {
            opened = true;
            in_memory(environment)
        })
        .unwrap();
        assert!(opened);
    }
}
