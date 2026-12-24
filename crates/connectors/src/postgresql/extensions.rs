//! Extensions of a PostgreSQL server (`docs/roadmaps/POSTGRESQL.md`,
//! decision 25), in the neutral form of `api::ExtensionInfo`: those
//! created in the database of the session are loaded (`pg_extension`),
//! those whose files the server has are installed
//! (`pg_available_extensions`). Every extension is in the files of the
//! server, those of its distribution (`contrib`) or added to them; the one
//! built into the engine is PL/pgSQL, which the server creates in every new
//! database (`initdb` puts it in `template1`,
//! https://www.postgresql.org/docs/current/plpgsql-overview.html).

use futures_util::future::BoxFuture;

use super::driver::rows;
use super::wire::Wire;
use crate::api::{ConnectorError, ExtensionInfo, ExtensionReader, ExtensionState};

/// Every extension the server has, with its version when created, those
/// created first, then by name.
const EXTENSIONS_QUERY: &str = "SELECT name, installed_version IS NOT NULL, installed_version, \
     coalesce(comment, '') FROM pg_available_extensions \
     ORDER BY installed_version IS NULL, name";

/// The extension built into the engine: the language PL/pgSQL.
const BUILT_IN: &str = "plpgsql";

/// Reader of the extensions through the connection of a session.
pub(super) struct PostgresqlExtensions<'a> {
    /// Connection of the session, borrowed for the reading.
    wire: &'a mut Wire,
}

impl<'a> PostgresqlExtensions<'a> {
    /// Reader on `wire`.
    pub(super) fn new(wire: &'a mut Wire) -> Self {
        Self { wire }
    }
}

impl ExtensionReader for PostgresqlExtensions<'_> {
    fn list(&mut self) -> BoxFuture<'_, Result<Vec<ExtensionInfo>, ConnectorError>> {
        Box::pin(async move {
            let rows = rows(self.wire, EXTENSIONS_QUERY).await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let mut cells = row.into_iter();
                    let mut next = || cells.next().flatten();
                    let name = next().unwrap_or_default();
                    let created = next().as_deref() == Some("t");
                    let version = next();
                    ExtensionInfo {
                        state: if created {
                            ExtensionState::Loaded
                        } else {
                            ExtensionState::Installed
                        },
                        built_in: name == BUILT_IN,
                        version,
                        description: next().unwrap_or_default(),
                        name,
                    }
                })
                .collect())
        })
    }
}
