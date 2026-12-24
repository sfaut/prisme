//! Prototype of the way (c) of `docs/roadmaps/POSTGRESQL.md`, decision 3: a
//! client of Prisme over `postgres-protocol`, that runs each statement
//! through the extended protocol in one round trip (`Parse`, `Bind` with
//! every result as text, `Describe` of the portal, `Execute`, `Sync`) and
//! reads its columns with their types and origins, its rows as the text of
//! the server, its count, its error and the transaction state of
//! `ReadyForQuery`. It opens its connections with or without TLS
//! (`tls.rs`), authenticates by `trust`, a password in clear, md5 or SCRAM
//! (with the channel binding of TLS when the server offers it), and cancels
//! a running statement by a connection of its own, with or without TLS.

use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::BytesMut;
use fallible_iterator::FallibleIterator;
use postgres_protocol::authentication::md5_hash;
use postgres_protocol::authentication::sasl::{
    ChannelBinding, SCRAM_SHA_256, SCRAM_SHA_256_PLUS, ScramSha256,
};
use postgres_protocol::message::{backend, frontend};
use rustls::pki_types::ServerName;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::tls::{self, Mode};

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
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(stream) => Pin::new(stream).poll_read(cx, buf),
            Stream::Tls(stream) => Pin::new(stream.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(stream) => Pin::new(stream).poll_write(cx, buf),
            Stream::Tls(stream) => Pin::new(stream.as_mut()).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(stream) => Pin::new(stream).poll_flush(cx),
            Stream::Tls(stream) => Pin::new(stream.as_mut()).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(stream) => Pin::new(stream).poll_shutdown(cx),
            Stream::Tls(stream) => Pin::new(stream.as_mut()).poll_shutdown(cx),
        }
    }
}

/// How the prototype reaches a server.
#[derive(Debug, Clone)]
pub struct Options {
    /// Port of the server on `127.0.0.1`.
    pub port: u16,
    /// Name of the server, checked against its certificate (`verify-full`).
    pub host_name: String,
    /// Account.
    pub user: String,
    /// Database.
    pub database: String,
    /// Its password, empty for none.
    pub password: String,
    /// Use of TLS.
    pub mode: Mode,
    /// Certificates of authority, for `verify-ca` and `verify-full`.
    pub authority: Option<PathBuf>,
}

impl Options {
    /// The account `postgres` on the database `postgres` of the server of
    /// `port`, without TLS.
    pub fn trust(port: u16) -> Options {
        Options {
            port,
            host_name: "127.0.0.1".to_string(),
            user: "postgres".to_string(),
            database: "postgres".to_string(),
            password: String::new(),
            mode: Mode::Disable,
            authority: None,
        }
    }
}

/// A connection opened by the prototype.
pub struct Wire {
    /// Socket to the server.
    stream: Stream,
    /// Bytes received and not read yet.
    received: BytesMut,
    /// Bytes of the messages to send.
    sent: BytesMut,
    /// Process of the server and its key, for a cancellation.
    key: (i32, i32),
    /// How the connection was opened, for a cancellation.
    options: Options,
    /// Mechanism of authentication the server asked.
    pub authentication: String,
}

/// Column of a result, as `RowDescription` describes it.
#[derive(Debug, Clone)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// OID of its type.
    pub type_oid: u32,
    /// OID of the table it comes from, 0 for none.
    pub table_oid: u32,
    /// Number of its column in that table, 0 for none.
    pub column_id: i16,
}

/// What a statement gave.
#[derive(Debug, Default)]
pub struct Answer {
    /// Its columns, empty for a statement without rows.
    pub columns: Vec<Column>,
    /// Its rows, each value as the text of the server, `None` for `NULL`.
    pub rows: Vec<Vec<Option<String>>>,
    /// Tag of `CommandComplete` (`INSERT 0 3`).
    pub tag: Option<String>,
    /// Its error: the SQLSTATE code and the message.
    pub error: Option<String>,
    /// Transaction state of the `ReadyForQuery` that ends it: `I` idle, `T`
    /// in a transaction, `E` in a failed transaction.
    pub status: char,
}

/// Opens the socket of `options`, and negotiates TLS on it when its mode
/// asks for it (`SSLRequest`, then the handshake); fails when the server
/// refuses TLS.
async fn open(options: &Options) -> Result<Stream, String> {
    let tcp = TcpStream::connect(("127.0.0.1", options.port))
        .await
        .map_err(|error| format!("connect: {error}"))?;
    tcp.set_nodelay(true).expect("no delay");
    let Some(config) = tls::config(options.mode, options.authority.as_deref()) else {
        return Ok(Stream::Plain(tcp));
    };
    let mut tcp = tcp;
    let mut request = BytesMut::new();
    frontend::ssl_request(&mut request);
    tcp.write_all(&request)
        .await
        .map_err(|error| error.to_string())?;
    let answer = tcp.read_u8().await.map_err(|error| error.to_string())?;
    if answer != b'S' {
        return Err(format!("TLS refused by the server ({})", answer as char));
    }
    let name =
        ServerName::try_from(options.host_name.clone()).map_err(|error| error.to_string())?;
    let stream = TlsConnector::from(config)
        .connect(name, tcp)
        .await
        .map_err(|error| format!("TLS: {error}"))?;
    Ok(Stream::Tls(Box::new(stream)))
}

/// Hash of the certificate of the server, for the channel binding
/// `tls-server-end-point` of SCRAM (SHA-256, the hash of its signature).
fn end_point(stream: &Stream) -> Option<Vec<u8>> {
    let Stream::Tls(stream) = stream else {
        return None;
    };
    let certificate = stream.get_ref().1.peer_certificates()?.first()?;
    Some(Sha256::digest(certificate.as_ref()).to_vec())
}

impl Wire {
    /// Opens a connection to the server of `port`, as the account
    /// `postgres` on the database `postgres`, with `trust`.
    pub async fn connect(port: u16) -> Wire {
        Wire::open(Options::trust(port))
            .await
            .unwrap_or_else(|error| panic!("{error}"))
    }

    /// Opens a connection as `options` says, through the authentication the
    /// server asks; the error of the server or of TLS when it fails.
    pub async fn open(options: Options) -> Result<Wire, String> {
        let stream = open(&options).await?;
        let mut wire = Wire {
            stream,
            received: BytesMut::with_capacity(64 * 1024),
            sent: BytesMut::new(),
            key: (0, 0),
            options,
            authentication: "trust".to_string(),
        };
        frontend::startup_message(
            [
                ("user", wire.options.user.as_str()),
                ("database", wire.options.database.as_str()),
                ("application_name", "Prisme"),
                ("client_encoding", "UTF8"),
            ],
            &mut wire.sent,
        )
        .expect("startup message");
        wire.flush().await;
        let mut scram: Option<ScramSha256> = None;
        loop {
            match wire.next().await {
                backend::Message::ReadyForQuery(_) => return Ok(wire),
                backend::Message::ErrorResponse(body) => return Err(error_text(&body)),
                backend::Message::BackendKeyData(body) => {
                    wire.key = (body.process_id(), body.secret_key())
                }
                backend::Message::AuthenticationCleartextPassword => {
                    wire.authentication = "password".to_string();
                    frontend::password_message(wire.options.password.as_bytes(), &mut wire.sent)
                        .expect("password");
                    wire.flush().await;
                }
                backend::Message::AuthenticationMd5Password(body) => {
                    wire.authentication = "md5".to_string();
                    let hash = md5_hash(
                        wire.options.user.as_bytes(),
                        wire.options.password.as_bytes(),
                        body.salt(),
                    );
                    frontend::password_message(hash.as_bytes(), &mut wire.sent).expect("password");
                    wire.flush().await;
                }
                backend::Message::AuthenticationSasl(body) => {
                    let mechanisms: Vec<String> = body
                        .mechanisms()
                        .map(|name| Ok(name.to_string()))
                        .collect()
                        .expect("mechanisms");
                    let (mechanism, binding) = match end_point(&wire.stream) {
                        Some(hash) if mechanisms.iter().any(|name| name == SCRAM_SHA_256_PLUS) => (
                            SCRAM_SHA_256_PLUS,
                            ChannelBinding::tls_server_end_point(hash),
                        ),
                        Some(_) => (SCRAM_SHA_256, ChannelBinding::unrequested()),
                        None => (SCRAM_SHA_256, ChannelBinding::unsupported()),
                    };
                    wire.authentication =
                        format!("{mechanism} (offered: {})", mechanisms.join(", "));
                    let client = ScramSha256::new(wire.options.password.as_bytes(), binding);
                    frontend::sasl_initial_response(mechanism, client.message(), &mut wire.sent)
                        .expect("SASL");
                    wire.flush().await;
                    scram = Some(client);
                }
                backend::Message::AuthenticationSaslContinue(body) => {
                    let client = scram.as_mut().expect("SCRAM started");
                    client
                        .update(body.data())
                        .map_err(|error| format!("SCRAM: {error}"))?;
                    frontend::sasl_response(client.message(), &mut wire.sent).expect("SASL");
                    wire.flush().await;
                }
                backend::Message::AuthenticationSaslFinal(body) => {
                    let client = scram.as_mut().expect("SCRAM started");
                    client
                        .finish(body.data())
                        .map_err(|error| format!("SCRAM: {error}"))?;
                }
                backend::Message::AuthenticationOk
                | backend::Message::ParameterStatus(_)
                | backend::Message::NoticeResponse(_) => {}
                _ => return Err("authentication not handled".to_string()),
            }
        }
    }

    /// Asks the server to cancel the running statement of this connection,
    /// through a connection of its own, with TLS when `mode` asks for it.
    pub fn canceller(
        &self,
        mode: Mode,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send + 'static {
        let mut options = self.options.clone();
        options.mode = mode;
        let (process, key) = self.key;
        async move {
            let mut stream = open(&options).await?;
            let mut request = BytesMut::new();
            frontend::cancel_request(process, key, &mut request);
            stream
                .write_all(&request)
                .await
                .map_err(|error| error.to_string())?;
            stream.flush().await.map_err(|error| error.to_string())?;
            let _ = stream.shutdown().await;
            Ok(())
        }
    }

    /// Sends the messages written in `sent`.
    async fn flush(&mut self) {
        self.stream
            .write_all(&self.sent)
            .await
            .expect("write to the server");
        self.sent.clear();
    }

    /// Reads the next message of the server.
    async fn next(&mut self) -> backend::Message {
        loop {
            if let Some(message) =
                backend::Message::parse(&mut self.received).expect("message of the server")
            {
                return message;
            }
            let read = self
                .stream
                .read_buf(&mut self.received)
                .await
                .expect("read from the server");
            assert!(read > 0, "connection closed by the server");
        }
    }

    /// Runs `sql` in one round trip, its rows asked as text, and reads all
    /// it gives up to `ReadyForQuery`.
    pub async fn run(&mut self, sql: &str) -> Answer {
        self.send(sql);
        self.flush().await;
        let mut answer = Answer::default();
        loop {
            match self.next().await {
                backend::Message::RowDescription(body) => {
                    answer.columns = body
                        .fields()
                        .map(|field| {
                            Ok(Column {
                                name: field.name().to_string(),
                                type_oid: field.type_oid(),
                                table_oid: field.table_oid(),
                                column_id: field.column_id(),
                            })
                        })
                        .collect()
                        .expect("columns");
                }
                backend::Message::DataRow(body) => {
                    let buffer = body.buffer();
                    let row = body
                        .ranges()
                        .map(|range| {
                            Ok(range
                                .map(|range| String::from_utf8_lossy(&buffer[range]).into_owned()))
                        })
                        .collect()
                        .expect("row");
                    answer.rows.push(row);
                }
                backend::Message::CommandComplete(body) => {
                    answer.tag = Some(body.tag().expect("tag").to_string());
                }
                backend::Message::ErrorResponse(body) => answer.error = Some(error_text(&body)),
                backend::Message::ReadyForQuery(body) => {
                    answer.status = body.status() as char;
                    return answer;
                }
                _ => {}
            }
        }
    }

    /// Runs `sql` in one round trip, and only counts its rows and the bytes
    /// of their values: the reading of a large result, without keeping it.
    pub async fn count(&mut self, sql: &str) -> (usize, usize) {
        self.send(sql);
        self.flush().await;
        let (mut rows, mut bytes) = (0, 0);
        loop {
            match self.next().await {
                backend::Message::DataRow(body) => {
                    rows += 1;
                    let buffer = body.buffer();
                    let mut ranges = body.ranges();
                    while let Some(range) = ranges.next().expect("row") {
                        if let Some(range) = range {
                            bytes += std::str::from_utf8(&buffer[range]).expect("UTF-8").len();
                        }
                    }
                }
                backend::Message::ErrorResponse(body) => panic!("{}", error_text(&body)),
                backend::Message::ReadyForQuery(_) => return (rows, bytes),
                _ => {}
            }
        }
    }

    /// Writes the messages that run `sql`: `Parse`, `Bind` with every
    /// result as text, `Describe` of the portal, `Execute`, `Sync`.
    fn send(&mut self, sql: &str) {
        frontend::parse("", sql, [], &mut self.sent).expect("Parse");
        frontend::bind(
            "",
            "",
            [],
            Vec::<()>::new(),
            |_, _| unreachable!(),
            [0],
            &mut self.sent,
        )
        .map_err(|_| ())
        .expect("Bind");
        frontend::describe(b'P', "", &mut self.sent).expect("Describe");
        frontend::execute("", 0, &mut self.sent).expect("Execute");
        frontend::sync(&mut self.sent);
    }
}

/// Code and message of an error of the server.
fn error_text(body: &backend::ErrorResponseBody) -> String {
    let (mut code, mut message) = (String::new(), String::new());
    let mut fields = body.fields();
    while let Ok(Some(field)) = fields.next() {
        match field.type_() {
            b'C' => code = String::from_utf8_lossy(field.value_bytes()).into_owned(),
            b'M' => message = String::from_utf8_lossy(field.value_bytes()).into_owned(),
            _ => {}
        }
    }
    format!("error {code} {message}")
}

/// Value of a `money` as PostgreSQL writes it in any locale, in plain
/// decimal: its digits, read whatever the symbol and the separators, the
/// last `scale` of them after the point, negative when the text has a `-`
/// or parentheses.
pub fn money_decimal(text: &str, scale: usize) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let negative = text.contains('-') || text.contains('(');
    let digits = format!("{digits:0>width$}", width = scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let sign = if negative { "-" } else { "" };
    if scale == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}
