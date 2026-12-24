//! The protocol of PostgreSQL, through `postgres-protocol`: Prisme's own
//! client (`docs/roadmaps/POSTGRESQL.md`, decision 3, the way (c), measured
//! in `docs/reference/PERFORMANCES.md`, section 20). A `Wire` is one
//! connection: it opens, with or without TLS (`tls.rs`), authenticates by
//! `trust`, a password in clear, md5 or SCRAM (bound to the TLS channel when
//! the server offers it), then runs each statement in one round trip: `Parse`,
//! `Bind` with every result as text, `Describe` of the portal, `Execute`
//! and `Sync` sent at once. The transaction state comes with each
//! `ReadyForQuery`, the notices and the parameters of the server between
//! the other messages.
//!
//! The statements have no name: they work through PgBouncer in
//! transaction mode, whatever its `max_prepared_statements`
//! (`docs/reference/SQL-COMPARISON.md`, section 8, "PgBouncer in transaction
//! mode"). A cancellation goes through a connection of its own (`cancel`), as
//! the protocol wants.

use std::collections::HashMap;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::BytesMut;
use fallible_iterator::FallibleIterator;
use postgres_protocol::authentication::md5_hash;
use postgres_protocol::authentication::sasl::{
    ChannelBinding, SCRAM_SHA_256, SCRAM_SHA_256_PLUS, ScramSha256,
};
use postgres_protocol::message::backend::{self, ErrorFields, Message};
use postgres_protocol::message::frontend;
use secrecy::ExposeSecret;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use super::sqlstate;
use super::tls;
use crate::api::{ServerSettings, TlsMode};
use crate::failure::{EngineAnswer, FailureCause};
use crate::outcome::{Notice, NoticeLevel};
use crate::server::CLIENT_NAME;
use crate::tls::{AuthorityError, client_config};

/// SQLSTATE of a statement stopped by a cancel request.
pub(crate) const QUERY_CANCELED: &str = "57014";

/// Socket of a connection, with or without TLS.
enum Stream {
    /// Without TLS.
    Plain(TcpStream),
    /// With TLS.
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(stream) => Pin::new(stream).poll_read(cx, buf),
            Self::Tls(stream) => Pin::new(stream.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(stream) => Pin::new(stream).poll_write(cx, buf),
            Self::Tls(stream) => Pin::new(stream.as_mut()).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(stream) => Pin::new(stream).poll_flush(cx),
            Self::Tls(stream) => Pin::new(stream.as_mut()).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(stream) => Pin::new(stream).poll_shutdown(cx),
            Self::Tls(stream) => Pin::new(stream.as_mut()).poll_shutdown(cx),
        }
    }
}

/// Answer of the server to a failure (`ErrorResponse`), by its fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ServerError {
    /// Severity, not translated (`ERROR`, `FATAL`).
    pub severity: String,
    /// SQLSTATE code (`42P01`).
    pub code: String,
    /// Message, in the language of `lc_messages`.
    pub message: String,
    /// Detail of the message.
    pub detail: Option<String>,
    /// Advice of the server.
    pub hint: Option<String>,
    /// Character of the statement where the error is, from 1; never that
    /// of a query inside a function (`internal_position`).
    pub position: Option<u32>,
}

impl ServerError {
    /// Reads the fields of an `ErrorResponse` or a `NoticeResponse`.
    fn read(mut fields: ErrorFields<'_>) -> Self {
        let mut error = Self::default();
        let mut localized = String::new();
        while let Ok(Some(field)) = fields.next() {
            let text = || String::from_utf8_lossy(field.value_bytes()).into_owned();
            match field.type_() {
                b'S' => localized = text(),
                b'V' => error.severity = text(),
                b'C' => error.code = text(),
                b'M' => error.message = text(),
                b'D' => error.detail = Some(text()),
                b'H' => error.hint = Some(text()),
                b'P' => error.position = text().parse().ok(),
                _ => {}
            }
        }
        // `V` comes from 9.6: before, only the translated severity.
        if error.severity.is_empty() {
            error.severity = localized;
        }
        error
    }

    /// The answer as Prisme shows it: its code, named, and its fields.
    pub(crate) fn cause(&self) -> FailureCause {
        FailureCause::Engine(Box::new(EngineAnswer {
            code: self.code.clone(),
            name: sqlstate::name(&self.code).to_string(),
            message: self.message.clone(),
            position: self.position,
            detail: self.detail.clone(),
            hint: self.hint.clone(),
        }))
    }

    /// The answer as a notice of the statement.
    fn notice(self) -> Notice {
        let level = match self.severity.as_str() {
            "WARNING" => NoticeLevel::Warning,
            _ => NoticeLevel::Note,
        };
        Notice {
            level,
            code: self.code,
            message: self.message,
        }
    }
}

/// Failure of a connection that is open, or opening.
#[derive(Debug)]
pub(crate) enum WireError {
    /// The network, or TLS on it.
    Io(io::Error),
    /// The server answered by an error.
    Server(Box<ServerError>),
    /// The server closed the connection.
    Closed,
    /// The server sent a message the client did not expect.
    Protocol(String),
}

impl WireError {
    /// Text written outside Prisme that explains the failure.
    pub(crate) fn cause(&self) -> FailureCause {
        match self {
            Self::Server(error) => error.cause(),
            Self::Io(error) => FailureCause::System {
                message: error.to_string(),
            },
            Self::Closed => FailureCause::Driver {
                message: "the server closed the connection".to_string(),
            },
            Self::Protocol(message) => FailureCause::Driver {
                message: message.clone(),
            },
        }
    }
}

impl From<io::Error> for WireError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl crate::failure::DriverError for WireError {
    fn cause(&self) -> FailureCause {
        WireError::cause(self)
    }

    /// Stopped by a cancel request (`cancel`).
    fn interrupted(&self) -> bool {
        matches!(self, Self::Server(error) if error.code == QUERY_CANCELED)
    }

    /// Never: a server holds no file that Prisme opens.
    fn not_a_database(&self) -> bool {
        false
    }
}

/// Why a connection could not open.
#[derive(Debug)]
pub(crate) enum OpenError {
    /// The network, TLS, or the server refused it.
    Wire(WireError),
    /// The server does not offer TLS, which the mode requires.
    TlsUnavailable,
    /// The certificate of authority of the settings does not read.
    Authority(AuthorityError),
    /// The server asks for an authentication the client does not know
    /// (GSSAPI, SSPI...), named.
    Unsupported(String),
}

impl From<WireError> for OpenError {
    fn from(error: WireError) -> Self {
        Self::Wire(error)
    }
}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        Self::Wire(WireError::Io(error))
    }
}

/// Transaction state of a connection, as `ReadyForQuery` tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransactionStatus {
    /// Outside a transaction (`I`).
    Idle,
    /// In a transaction (`T`).
    InTransaction,
    /// In a failed transaction, which only a `ROLLBACK` ends (`E`).
    Failed,
}

impl TransactionStatus {
    /// State of the byte of `ReadyForQuery`.
    fn of(byte: u8) -> Self {
        match byte {
            b'T' => Self::InTransaction,
            b'E' => Self::Failed,
            _ => Self::Idle,
        }
    }
}

/// Key of a connection on its server, that a cancel request gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BackendKey {
    /// Process of the server (`pg_backend_pid()`).
    pub process: i32,
    /// Secret of the connection.
    pub secret: i32,
}

/// A connection to a server of PostgreSQL.
pub(crate) struct Wire {
    /// Socket to the server.
    stream: Stream,
    /// Bytes received and not read yet.
    received: BytesMut,
    /// Bytes of the messages to send.
    sent: BytesMut,
    /// Key of the connection, for a cancel request.
    pub key: BackendKey,
    /// Transaction state of the last `ReadyForQuery`.
    pub status: TransactionStatus,
    /// Parameters the server reports (`server_version`,
    /// `standard_conforming_strings`, `TimeZone`...), as last reported.
    pub parameters: HashMap<String, String>,
    /// Notices received since the last statement started.
    pub notices: Vec<Notice>,
    /// Has the connection failed for good (closed, network)? It then sends
    /// nothing more.
    broken: bool,
}

/// Opens the socket of `settings`, and negotiates TLS on it as their mode
/// asks (`SSLRequest`, then the handshake); with `TlsMode::Prefer`, in
/// clear when the server does not offer TLS.
async fn open_stream(settings: &ServerSettings) -> Result<Stream, OpenError> {
    let mut tcp = TcpStream::connect((settings.host.as_str(), settings.port)).await?;
    tcp.set_nodelay(true)?;
    let Some(config) = client_config(&settings.tls).map_err(OpenError::Authority)? else {
        return Ok(Stream::Plain(tcp));
    };
    let mut request = BytesMut::new();
    frontend::ssl_request(&mut request);
    tcp.write_all(&request).await?;
    match tcp.read_u8().await? {
        b'S' => {}
        b'N' if settings.tls.mode == TlsMode::Prefer => return Ok(Stream::Plain(tcp)),
        b'N' => return Err(OpenError::TlsUnavailable),
        other => {
            return Err(OpenError::Wire(WireError::Protocol(format!(
                "unexpected answer to the TLS request: {other}"
            ))));
        }
    }
    let name = tls::server_name(&settings.host)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let stream = TlsConnector::from(config).connect(name, tcp).await?;
    Ok(Stream::Tls(Box::new(stream)))
}

/// Data of the channel binding of the TLS stream `stream`, `None` without
/// TLS or without a hash for its certificate (`tls::end_point`).
fn end_point(stream: &Stream) -> Option<Vec<u8>> {
    let Stream::Tls(stream) = stream else {
        return None;
    };
    let certificate = stream.get_ref().1.peer_certificates()?.first()?;
    tls::end_point(certificate)
}

impl Wire {
    /// Opens a connection to the server of `settings`, on the database
    /// `database` (`None`: that of the account), through the authentication
    /// the server asks for; named by its `application_name`
    /// (`server::CLIENT_NAME`), its values in UTF-8.
    pub(crate) async fn open(
        settings: &ServerSettings,
        database: Option<&str>,
    ) -> Result<Self, OpenError> {
        let stream = open_stream(settings).await?;
        let mut wire = Self {
            stream,
            received: BytesMut::with_capacity(64 * 1024),
            sent: BytesMut::new(),
            key: BackendKey::default(),
            status: TransactionStatus::Idle,
            parameters: HashMap::new(),
            notices: Vec::new(),
            broken: false,
        };
        let mut parameters = vec![
            ("user", settings.username.as_str()),
            ("application_name", CLIENT_NAME),
            ("client_encoding", "UTF8"),
        ];
        if let Some(database) = database.filter(|database| !database.is_empty()) {
            parameters.push(("database", database));
        }
        frontend::startup_message(parameters, &mut wire.sent)?;
        wire.flush().await?;
        wire.authenticate(settings).await?;
        loop {
            match wire.next().await? {
                Message::ReadyForQuery(_) => return Ok(wire),
                Message::BackendKeyData(body) => {
                    wire.key = BackendKey {
                        process: body.process_id(),
                        secret: body.secret_key(),
                    }
                }
                Message::ErrorResponse(body) => {
                    return Err(
                        WireError::Server(Box::new(ServerError::read(body.fields()))).into(),
                    );
                }
                _ => {}
            }
        }
    }

    /// Answers the requests of authentication of the server until it
    /// accepts the account (`AuthenticationOk`).
    async fn authenticate(&mut self, settings: &ServerSettings) -> Result<(), OpenError> {
        let password = settings.password.expose_secret().as_bytes();
        let mut scram: Option<ScramSha256> = None;
        loop {
            match self.next().await? {
                Message::AuthenticationOk => return Ok(()),
                Message::AuthenticationCleartextPassword => {
                    frontend::password_message(password, &mut self.sent)?;
                }
                Message::AuthenticationMd5Password(body) => {
                    let hash = md5_hash(settings.username.as_bytes(), password, body.salt());
                    frontend::password_message(hash.as_bytes(), &mut self.sent)?;
                }
                Message::AuthenticationSasl(body) => {
                    let mechanisms: Vec<String> = body
                        .mechanisms()
                        .map(|name| Ok(name.to_string()))
                        .collect()
                        .map_err(WireError::Io)?;
                    let offers = |name: &str| mechanisms.iter().any(|offered| offered == name);
                    let (mechanism, binding) = match end_point(&self.stream) {
                        Some(hash) if offers(SCRAM_SHA_256_PLUS) => (
                            SCRAM_SHA_256_PLUS,
                            ChannelBinding::tls_server_end_point(hash),
                        ),
                        Some(_) => (SCRAM_SHA_256, ChannelBinding::unrequested()),
                        None => (SCRAM_SHA_256, ChannelBinding::unsupported()),
                    };
                    if !offers(SCRAM_SHA_256) && mechanism == SCRAM_SHA_256 {
                        return Err(OpenError::Unsupported(mechanisms.join(", ")));
                    }
                    let client = ScramSha256::new(password, binding);
                    frontend::sasl_initial_response(mechanism, client.message(), &mut self.sent)?;
                    scram = Some(client);
                }
                Message::AuthenticationSaslContinue(body) => {
                    let client = scram.as_mut().ok_or_else(|| unexpected("SASL"))?;
                    client.update(body.data())?;
                    frontend::sasl_response(client.message(), &mut self.sent)?;
                }
                Message::AuthenticationSaslFinal(body) => {
                    let client = scram.as_mut().ok_or_else(|| unexpected("SASL"))?;
                    client.finish(body.data())?;
                    continue;
                }
                Message::AuthenticationGss | Message::AuthenticationGssContinue(_) => {
                    return Err(OpenError::Unsupported("GSSAPI".to_string()));
                }
                Message::AuthenticationSspi => {
                    return Err(OpenError::Unsupported("SSPI".to_string()));
                }
                Message::AuthenticationKerberosV5 => {
                    return Err(OpenError::Unsupported("Kerberos V5".to_string()));
                }
                Message::AuthenticationScmCredential => {
                    return Err(OpenError::Unsupported("SCM credential".to_string()));
                }
                Message::ErrorResponse(body) => {
                    return Err(
                        WireError::Server(Box::new(ServerError::read(body.fields()))).into(),
                    );
                }
                _ => return Err(unexpected("authentication").into()),
            }
            self.flush().await?;
        }
    }

    /// Sends the messages written in `sent`.
    pub(crate) async fn flush(&mut self) -> Result<(), WireError> {
        if self.broken {
            return Err(WireError::Closed);
        }
        let written = self.stream.write_all(&self.sent).await;
        self.sent.clear();
        written.map_err(|error| self.fail(error.into()))
    }

    /// Marks the connection failed for good, and gives back `error`.
    fn fail(&mut self, error: WireError) -> WireError {
        self.broken = true;
        error
    }

    /// Has the connection failed for good?
    pub(crate) fn is_broken(&self) -> bool {
        self.broken
    }

    /// Reads the next message of the server; keeps the notices
    /// (`notices`) and the parameters (`parameters`) it sends between the
    /// others, the transaction state of a `ReadyForQuery` (`status`), and
    /// drops its notifications (`NOTIFY`). Cancel-safe: a read
    /// stopped keeps what it received.
    pub(crate) async fn next(&mut self) -> Result<Message, WireError> {
        loop {
            let parsed =
                Message::parse(&mut self.received).map_err(|error| self.fail(error.into()))?;
            match parsed {
                Some(Message::NoticeResponse(body)) => {
                    let notice = ServerError::read(body.fields()).notice();
                    self.notices.push(notice);
                }
                Some(Message::ParameterStatus(body)) => {
                    if let (Ok(name), Ok(value)) = (body.name(), body.value()) {
                        self.parameters.insert(name.to_string(), value.to_string());
                    }
                }
                Some(Message::NotificationResponse(_)) => {}
                Some(Message::ReadyForQuery(body)) => {
                    self.status = TransactionStatus::of(body.status());
                    return Ok(Message::ReadyForQuery(body));
                }
                Some(Message::ErrorResponse(body)) => {
                    let error = ServerError::read(body.fields());
                    // A fatal error ends the connection: the server closes it.
                    if matches!(error.severity.as_str(), "FATAL" | "PANIC") {
                        self.broken = true;
                    }
                    return Ok(Message::ErrorResponse(body));
                }
                Some(message) => return Ok(message),
                None => {
                    if self.broken {
                        return Err(WireError::Closed);
                    }
                    let read = self
                        .stream
                        .read_buf(&mut self.received)
                        .await
                        .map_err(|error| self.fail(error.into()))?;
                    if read == 0 {
                        return Err(self.fail(WireError::Closed));
                    }
                }
            }
        }
    }

    /// Sends the statement `sql` in one round trip, its rows asked as
    /// text: `Parse`, `Bind`, `Describe` of the portal, `Execute`, `Sync`,
    /// all without a name. The notices of the previous statement are
    /// dropped.
    pub(crate) async fn send(&mut self, sql: &str) -> Result<(), WireError> {
        self.notices.clear();
        frontend::parse("", sql, [], &mut self.sent)?;
        frontend::bind(
            "",
            "",
            [],
            Vec::<()>::new(),
            |_, _| unreachable!("a statement without parameters"),
            [0],
            &mut self.sent,
        )
        .map_err(|_| unexpected("Bind"))?;
        frontend::describe(b'P', "", &mut self.sent)?;
        frontend::execute("", 0, &mut self.sent)?;
        frontend::sync(&mut self.sent);
        self.flush().await
    }

    /// Answers a `COPY ... FROM STDIN` by a failure, Prisme sending no rows:
    /// the server answers by an error, then waits for a `Sync`, the first
    /// one having arrived during the copy, which ignores it.
    pub(crate) async fn refuse_copy(&mut self) -> Result<(), WireError> {
        frontend::copy_fail("COPY FROM STDIN is not supported by Prisme", &mut self.sent)?;
        frontend::sync(&mut self.sent);
        self.flush().await
    }

    /// Reads the messages up to `ReadyForQuery`, the end of a statement.
    pub(crate) async fn drain(&mut self) -> Result<(), WireError> {
        loop {
            if let Message::ReadyForQuery(_) = self.next().await? {
                return Ok(());
            }
        }
    }

    /// Checks that the connection is open, by a `Sync` alone, whose
    /// `ReadyForQuery` also tells the transaction state.
    pub(crate) async fn ping(&mut self) -> Result<(), WireError> {
        frontend::sync(&mut self.sent);
        self.flush().await?;
        self.drain().await
    }

    /// Runs `sql` and reads all its rows, each value as text (`None` for
    /// `NULL`): the queries of Prisme itself (identity, catalog), whose
    /// results are small.
    pub(crate) async fn query(&mut self, sql: &str) -> Result<Vec<Vec<Option<String>>>, WireError> {
        self.send(sql).await?;
        let mut rows = Vec::new();
        let mut failure = None;
        loop {
            match self.next().await? {
                Message::DataRow(body) => {
                    let buffer = body.buffer();
                    let row = body
                        .ranges()
                        .map(|range| {
                            Ok(range
                                .map(|range| String::from_utf8_lossy(&buffer[range]).into_owned()))
                        })
                        .collect()
                        .map_err(WireError::Io)?;
                    rows.push(row);
                }
                Message::ErrorResponse(body) => {
                    failure = Some(ServerError::read(body.fields()));
                }
                Message::CopyInResponse(_) => self.refuse_copy().await?,
                Message::ReadyForQuery(_) => {
                    return match failure {
                        Some(error) => Err(WireError::Server(Box::new(error))),
                        None => Ok(rows),
                    };
                }
                _ => {}
            }
        }
    }

    /// Ends the connection: `Terminate`, then the socket closed; a failure
    /// changes nothing.
    pub(crate) async fn close(mut self) {
        if !self.broken {
            frontend::terminate(&mut self.sent);
            let _ = self.flush().await;
        }
        let _ = self.stream.shutdown().await;
    }
}

/// Error of a message the client did not expect.
fn unexpected(context: &str) -> WireError {
    WireError::Protocol(format!("unexpected message of the server ({context})"))
}

/// Error of the server in an `ErrorResponse`.
pub(crate) fn server_error(body: &backend::ErrorResponseBody) -> ServerError {
    ServerError::read(body.fields())
}

/// Asks the server of `settings` to cancel the running statement of the
/// connection of key `key`, through a connection of its own, with TLS as
/// the settings ask for it.
pub(crate) async fn cancel(settings: &ServerSettings, key: BackendKey) -> Result<(), OpenError> {
    let mut stream = open_stream(settings).await?;
    let mut request = BytesMut::new();
    frontend::cancel_request(key.process, key.secret, &mut request);
    stream.write_all(&request).await?;
    stream.flush().await?;
    let _ = stream.shutdown().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_transaction_state() {
        assert_eq!(TransactionStatus::of(b'I'), TransactionStatus::Idle);
        assert_eq!(
            TransactionStatus::of(b'T'),
            TransactionStatus::InTransaction
        );
        assert_eq!(TransactionStatus::of(b'E'), TransactionStatus::Failed);
    }

    #[test]
    fn names_the_code_of_an_answer() {
        let error = ServerError {
            severity: "ERROR".to_string(),
            code: "23505".to_string(),
            message: "duplicate key value violates unique constraint \"t_pkey\"".to_string(),
            detail: Some("Key (a)=(1) already exists.".to_string()),
            hint: None,
            position: None,
        };
        let FailureCause::Engine(answer) = error.cause() else {
            panic!("an answer of the engine");
        };
        assert_eq!(answer.name, "unique_violation");
        assert_eq!(
            answer.detail.as_deref(),
            Some("Key (a)=(1) already exists.")
        );
    }

    #[test]
    fn tells_a_warning_from_a_note() {
        let notice = |severity: &str| {
            ServerError {
                severity: severity.to_string(),
                ..ServerError::default()
            }
            .notice()
            .level
        };
        assert_eq!(notice("WARNING"), NoticeLevel::Warning);
        assert_eq!(notice("NOTICE"), NoticeLevel::Note);
        assert_eq!(notice("INFO"), NoticeLevel::Note);
    }
}
