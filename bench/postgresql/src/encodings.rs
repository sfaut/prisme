//! Measures of the encodings of PostgreSQL (`docs/roadmaps/POSTGRESQL.md`,
//! decision 26): databases in `LATIN1` and `SQL_ASCII` beside the usual
//! `UTF8`, read with `client_encoding = UTF8`, and a session that changes
//! its `client_encoding`; each value read three ways: the simple protocol
//! of `tokio-postgres`, its extended protocol (`query`, a `String` read
//! from the binary format), and the prototype of `protocol.rs`, which
//! decodes the text with `String::from_utf8_lossy`.

use crate::protocol::{Options, Wire};
use crate::{SERVERS, connect, connect_to, error_text, on_every_server};

/// Databases of the measure, with their encoding.
const DATABASES: &[(&str, &str)] = &[
    ("measures_latin1", "LATIN1"),
    ("measures_sqlascii", "SQL_ASCII"),
];

/// Cases: a label, the database, statements run first in the session, and
/// the query whose single value is read.
const CASES: &[(&str, &str, &str, &str)] = &[
    (
        "LATIN1: server and client encodings",
        "measures_latin1",
        "",
        "SELECT current_setting('server_encoding') || ' / ' || current_setting('client_encoding')",
    ),
    ("LATIN1: 'é'", "measures_latin1", "", "SELECT 'é'"),
    (
        "LATIN1: 'ω', outside LATIN1",
        "measures_latin1",
        "",
        "SELECT 'ω'",
    ),
    ("LATIN1: chr(233)", "measures_latin1", "", "SELECT chr(233)"),
    (
        "SQL_ASCII: server and client encodings",
        "measures_sqlascii",
        "",
        "SELECT current_setting('server_encoding') || ' / ' || current_setting('client_encoding')",
    ),
    (
        "SQL_ASCII: 'é' (the bytes of UTF-8, kept)",
        "measures_sqlascii",
        "",
        "SELECT 'é'",
    ),
    (
        "SQL_ASCII: the byte E9 alone (é of LATIN1)",
        "measures_sqlascii",
        "",
        "SELECT E'\\xe9'",
    ),
    (
        "SQL_ASCII: length of 'é'",
        "measures_sqlascii",
        "",
        "SELECT length('é')::text",
    ),
    (
        "SQL_ASCII, client_encoding set to LATIN1: the byte E9 alone",
        "measures_sqlascii",
        "SET client_encoding = 'LATIN1'",
        "SELECT E'\\xe9'",
    ),
    (
        "SQL_ASCII: the byte E9 stored by a client in LATIN1, read in UTF8",
        "measures_sqlascii",
        "SET client_encoding = 'LATIN1'; CREATE TABLE IF NOT EXISTS legacy AS SELECT E'\\xe9' AS v; RESET client_encoding",
        "SELECT v FROM legacy",
    ),
    (
        "UTF8, client_encoding set to LATIN1: chr(233), é",
        "postgres",
        "SET client_encoding = 'LATIN1'",
        "SELECT chr(233)",
    ),
    (
        "UTF8, client_encoding set to LATIN1: chr(969), ω",
        "postgres",
        "SET client_encoding = 'LATIN1'",
        "SELECT chr(969)",
    ),
    (
        "UTF8, client_encoding set to SQL_ASCII: chr(233), é",
        "postgres",
        "SET client_encoding = 'SQL_ASCII'",
        "SELECT chr(233)",
    ),
];

/// Text of a value: printable, its bytes shown when it is not plain ASCII.
fn shown(text: &str) -> String {
    if text.is_ascii() {
        return text.to_string();
    }
    let bytes: Vec<String> = text.bytes().map(|byte| format!("{byte:02X}")).collect();
    format!("{text} ({})", bytes.join(" "))
}

/// The statements of `before`, separated by `; `, each sent on its own: a
/// text of several statements is decoded with the `client_encoding` it
/// arrives under, before its `SET client_encoding` takes effect.
fn statements(before: &str) -> impl Iterator<Item = &str> {
    before.split("; ").filter(|statement| !statement.is_empty())
}

/// The value of `sql` through the simple protocol of `tokio-postgres`.
async fn simple(port: u16, database: &str, before: &str, sql: &str) -> String {
    let session = connect_to(port, database).await;
    for statement in statements(before) {
        if let Err(error) = session.client.batch_execute(statement).await {
            return error_text(&error);
        }
    }
    match session.client.simple_query(sql).await {
        Ok(messages) => messages
            .iter()
            .find_map(|message| match message {
                tokio_postgres::SimpleQueryMessage::Row(row) => Some(match row.try_get(0) {
                    Ok(Some(text)) => shown(text),
                    Ok(None) => "NULL".to_string(),
                    Err(error) => format!("unreadable: {error}"),
                }),
                _ => None,
            })
            .unwrap_or_else(|| "no row".to_string()),
        Err(error) => error_text(&error),
    }
}

/// The value of `sql` through the extended protocol of `tokio-postgres`.
async fn extended(port: u16, database: &str, before: &str, sql: &str) -> String {
    let session = connect_to(port, database).await;
    for statement in statements(before) {
        if let Err(error) = session.client.batch_execute(statement).await {
            return error_text(&error);
        }
    }
    match session.client.query_one(sql, &[]).await {
        Ok(row) => match row.try_get::<_, Option<String>>(0) {
            Ok(Some(text)) => shown(&text),
            Ok(None) => "NULL".to_string(),
            Err(error) => format!("unreadable: {error}"),
        },
        Err(error) => error_text(&error),
    }
}

/// The value of `sql` through the prototype.
async fn prototype(port: u16, database: &str, before: &str, sql: &str) -> String {
    let mut options = Options::trust(port);
    options.database = database.to_string();
    let mut wire = match Wire::open(options).await {
        Ok(wire) => wire,
        Err(error) => return error,
    };
    for statement in statements(before) {
        if let Some(error) = wire.run(statement).await.error {
            return error;
        }
    }
    let answer = wire.run(sql).await;
    if let Some(error) = answer.error {
        return error;
    }
    match answer.rows.first().and_then(|row| row.first()) {
        Some(Some(text)) => shown(text),
        Some(None) => "NULL".to_string(),
        None => "no row".to_string(),
    }
}

/// Creates the databases of the measure on every server.
async fn create_databases() {
    for (_, port) in SERVERS {
        let admin = connect(port).await;
        for (name, encoding) in DATABASES {
            for sql in [
                format!("DROP DATABASE IF EXISTS {name}"),
                format!(
                    "CREATE DATABASE {name} TEMPLATE template0 ENCODING '{encoding}' LC_COLLATE 'C' LC_CTYPE 'C'"
                ),
            ] {
                admin
                    .client
                    .batch_execute(&sql)
                    .await
                    .expect("database of the measure");
            }
        }
    }
}

/// Drops the databases of the measure on every server.
async fn drop_databases() {
    for (_, port) in SERVERS {
        let admin = connect(port).await;
        for (name, _) in DATABASES {
            admin
                .client
                .batch_execute(&format!("DROP DATABASE IF EXISTS {name}"))
                .await
                .expect("drop of a database of the measure");
        }
    }
}

/// The cases read the three ways, one table per way.
pub async fn encodings() {
    create_databases().await;
    let labels: Vec<&str> = CASES.iter().map(|case| case.0).collect();
    on_every_server(
        "Encodings: simple protocol of tokio-postgres",
        "Case",
        &labels,
        |port, _| async move {
            let mut values = Vec::new();
            for (_, database, before, sql) in CASES {
                values.push(simple(port, database, before, sql).await);
            }
            values
        },
    )
    .await;
    on_every_server(
        "Encodings: extended protocol of tokio-postgres",
        "Case",
        &labels,
        |port, _| async move {
            let mut values = Vec::new();
            for (_, database, before, sql) in CASES {
                values.push(extended(port, database, before, sql).await);
            }
            values
        },
    )
    .await;
    on_every_server(
        "Encodings: prototype (from_utf8_lossy)",
        "Case",
        &labels,
        |port, _| async move {
            let mut values = Vec::new();
            for (_, database, before, sql) in CASES {
                values.push(prototype(port, database, before, sql).await);
            }
            values
        },
    )
    .await;
    drop_databases().await;
}
