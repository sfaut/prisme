//! A session on a ClickHouse server, over requests that share nothing else:
//! its identifier (`session_id`), under which the server keeps the current
//! database, the settings and the temporary tables from one request to the
//! next (`docs/reference/SQL-COMPARISON.md`, section 9, "Sessions").
//!
//! The first request creates the session; each one after it asks for an
//! existing one (`session_check`), so that an expired session is told (372),
//! never replaced in silence by a new one without its temporary tables
//! (`docs/roadmaps/CLICKHOUSE.md`, decision 5). The server forgets a session
//! idle for longer than its delay: an hour is asked for, the most it grants
//! by default, and `Link::KEEP_ALIVE` renews it.

use std::time::Duration;

use reqwest::Response;
use rustls::crypto::aws_lc_rs::default_provider;

use super::failure;
use super::http::{Http, HttpError};
use super::values;
use crate::api::ConnectorError;
use crate::server::{ServerTarget, SideLink, TextRows};

/// Format of the results: a line of the names, a line of the types, then the
/// rows.
const FORMAT: &str = "TabSeparatedWithNamesAndTypes";

/// Code of a delay of session longer than the server allows
/// (`INVALID_SESSION_TIMEOUT`).
const DELAY_REFUSED: u32 = 374;

/// Delay of a session asked for, in seconds: the default
/// `max_session_timeout` of the server.
const LONGEST_DELAY: u32 = 3600;

/// Delay to end a session on the server, which nothing waits for.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

/// Query of the identity of a server.
const IDENTITY_QUERY: &str = "SELECT version(), toString(getSetting('readonly'))";

/// Session of the server, as its requests name it.
#[derive(Clone)]
struct Key {
    /// Identifier, drawn at random.
    id: String,
    /// Delay before the server forgets it once idle, in seconds; `None`,
    /// that of the server (60 seconds by default), where it refuses
    /// `LONGEST_DELAY`.
    delay: Option<u32>,
}

/// What the server and the account of a session are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Identity {
    /// Version of the server.
    pub version: String,
    /// `readonly` of the account: 0, open to the writes; 1, which refuses
    /// any change of a setting too; 2.
    pub readonly: String,
}

impl Identity {
    /// Does the account refuse any setting (`readonly=1`)?
    pub(super) fn refuses_settings(&self) -> bool {
        self.readonly == "1"
    }
}

/// Requests of a session, or beside it.
#[derive(Clone)]
pub(crate) struct Link {
    /// Client of the server.
    http: Http,
    /// Session of the requests; `None` for those beside it.
    session: Option<Key>,
    /// Server and account, once the session is open.
    pub identity: Identity,
}

impl Link {
    /// Requests to the server of `target`, without a session.
    pub(super) fn beside(target: &ServerTarget) -> Result<Self, ConnectorError> {
        let http = Http::new(&target.settings)
            .map_err(|error| ConnectorError::Connect(failure::unusable(target, &error)))?;
        Ok(Self {
            http,
            session: None,
            identity: Identity::default(),
        })
    }

    /// The same requests, without the session: they run while a statement
    /// of the session does.
    pub(super) fn without_session(&self) -> Self {
        Self {
            session: None,
            ..self.clone()
        }
    }

    /// Creates a session on the server, checks that `database` can be read,
    /// and reads the identity of the server.
    pub(super) async fn open(&mut self, database: Option<&str>) -> Result<(), HttpError> {
        let mut key = Key {
            id: random_id(),
            delay: Some(LONGEST_DELAY),
        };
        let rows = match self.create(&key, database).await {
            Err(error) if error.code() == Some(DELAY_REFUSED) => {
                key.delay = None;
                self.create(&key, database).await?
            }
            created => created?,
        };
        if let Some([Some(version), Some(readonly)]) = rows.first().map(Vec::as_slice) {
            self.identity = Identity {
                version: version.clone(),
                readonly: readonly.clone(),
            };
        }
        self.session = Some(key);
        Ok(())
    }

    /// First request of the session `key`, which creates it.
    async fn create(&self, key: &Key, database: Option<&str>) -> Result<TextRows, HttpError> {
        let mut parameters = vec![
            ("default_format", FORMAT.to_string()),
            ("session_id", key.id.clone()),
        ];
        parameters.extend(
            key.delay
                .map(|delay| ("session_timeout", delay.to_string())),
        );
        parameters.extend(database.map(|database| ("database", database.to_string())));
        read(self.http.send(IDENTITY_QUERY, &parameters).await?).await
    }

    /// Identifier of the session, empty beside it.
    pub(super) fn session_id(&self) -> &str {
        self.session.as_ref().map_or("", |key| &key.id)
    }

    /// Delay between two requests that keep an idle session: a quarter of
    /// its own.
    pub(super) fn keep_alive(&self) -> Duration {
        let delay = self.session.as_ref().and_then(|key| key.delay);
        Duration::from_secs(u64::from(delay.unwrap_or(60) / 4))
    }

    /// Sends `sql` with the parameters `more` beside those of the session,
    /// and gives its answer once its headers are there.
    pub(super) async fn send(
        &self,
        sql: &str,
        more: &[(&'static str, String)],
    ) -> Result<Response, HttpError> {
        let mut parameters = vec![("default_format", FORMAT.to_string())];
        if let Some(key) = &self.session {
            parameters.push(("session_id", key.id.clone()));
            parameters.push(("session_check", "1".to_string()));
            parameters.extend(
                key.delay
                    .map(|delay| ("session_timeout", delay.to_string())),
            );
        }
        parameters.extend_from_slice(more);
        self.http.send(sql, &parameters).await
    }

    /// Runs `sql` and reads its rows as text.
    pub(super) async fn rows(&self, sql: &str) -> Result<TextRows, HttpError> {
        read(self.send(sql, &[]).await?).await
    }

    /// Ends the session on the server, with its temporary tables; a failure
    /// changes nothing, the server forgets it later.
    pub(super) async fn end(&self) {
        if self.session.is_some() {
            let last = [("close_session", "1".to_string())];
            let _ = tokio::time::timeout(CLOSE_TIMEOUT, self.send("SELECT 1", &last)).await;
        }
    }
}

/// Rows of the answer `response`, read whole.
async fn read(response: Response) -> Result<TextRows, HttpError> {
    let body = response.bytes().await?;
    let mut lines = body.split(|byte| *byte == b'\n');
    // The names, then the types.
    if lines.next().is_none_or(<[u8]>::is_empty) || lines.next().is_none() {
        return Ok(Vec::new());
    }
    let mut rows: TextRows = lines.map(values::texts).collect();
    // What follows the last line break.
    rows.pop();
    Ok(rows)
}

/// Identifier that no one guesses: the account of a session can use it.
fn random_id() -> String {
    let mut bytes = [0; 16];
    default_provider()
        .secure_random
        .fill(&mut bytes)
        .expect("the system gives random bytes");
    let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("prisme-{digits}")
}

impl SideLink for Link {
    type Error = HttpError;

    async fn open(target: &ServerTarget) -> Result<Self, ConnectorError> {
        Self::beside(target)
    }

    async fn rows(&mut self, sql: &str) -> Result<TextRows, HttpError> {
        Self::rows(self, sql).await
    }

    async fn close(self) {
        self.end().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_an_identifier_per_session() {
        let id = random_id();
        assert_eq!(id.len(), "prisme-".len() + 32);
        assert_ne!(id, random_id());
    }
}
