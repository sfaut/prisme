//! Prototype of the way (c) of `docs/ROADMAP-POSTGRESQL.md`, decision 3: a
//! client of Prisme over `postgres-protocol`, that runs each statement
//! through the extended protocol in one round trip (`Parse`, `Bind` with
//! every result as text, `Describe` of the portal, `Execute`, `Sync`) and
//! reads its columns with their types and origins, its rows as the text of
//! the server, its count, its error and the transaction state of
//! `ReadyForQuery`. Without TLS, and with the authentication `trust` of the
//! containers of the version research only: enough to compare it with the
//! way (a), `prepare` then the simple protocol of `tokio-postgres`.

use bytes::BytesMut;
use fallible_iterator::FallibleIterator;
use postgres_protocol::message::{backend, frontend};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// A connection opened by the prototype.
pub struct Wire {
    /// Socket to the server.
    stream: TcpStream,
    /// Bytes received and not read yet.
    received: BytesMut,
    /// Bytes of the messages to send.
    sent: BytesMut,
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

impl Wire {
    /// Opens a connection to the server of `port`, as the account
    /// `postgres` on the database `postgres`, with `trust`.
    pub async fn connect(port: u16) -> Wire {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("server of the measure");
        stream.set_nodelay(true).expect("no delay");
        let mut wire = Wire {
            stream,
            received: BytesMut::with_capacity(64 * 1024),
            sent: BytesMut::new(),
        };
        frontend::startup_message(
            [
                ("user", "postgres"),
                ("database", "postgres"),
                ("application_name", "Prisme"),
                ("client_encoding", "UTF8"),
            ],
            &mut wire.sent,
        )
        .expect("startup message");
        wire.flush().await;
        loop {
            match wire.next().await {
                backend::Message::ReadyForQuery(_) => return wire,
                backend::Message::ErrorResponse(body) => panic!("{}", error_text(&body)),
                backend::Message::AuthenticationOk
                | backend::Message::ParameterStatus(_)
                | backend::Message::BackendKeyData(_)
                | backend::Message::NoticeResponse(_) => {}
                _ => panic!("authentication other than trust"),
            }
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
