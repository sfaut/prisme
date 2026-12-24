//! Measures through PgBouncer in transaction mode
//! (`docs/roadmaps/POSTGRESQL.md`, decision 3): the container
//! `prisme-probe-pgbouncer-1.26.1` in front of the server 18.7, with
//! `max_prepared_statements = 0`, then set to 200 by its console. What a
//! session of Prisme keeps or loses there: the server process of each
//! statement, the settings and the temporary tables of a session, `prepare` of
//! `tokio-postgres` (named statements) against the unnamed statements of the
//! prototype, the transaction state, the notices, the cancellation.

use std::time::{Duration, Instant};

use crate::protocol::{Options, Wire};
use crate::tls::Mode;
use crate::{Session, connect_to, error_text, first_row};

/// Port of PgBouncer on `127.0.0.1`.
const PORT: u16 = 6432;

/// Version of the server behind it.
const SERVER: &str = "18.7";

/// Opens a session of `tokio-postgres` through PgBouncer.
async fn session() -> Session {
    connect_to(PORT, "postgres").await
}

/// Opens a session of the prototype through PgBouncer.
async fn wire() -> Wire {
    Wire::open(Options::trust(PORT))
        .await
        .unwrap_or_else(|error| panic!("PgBouncer: {error}"))
}

/// First value of `sql` through the prototype, or its error.
async fn wire_value(wire: &mut Wire, sql: &str) -> String {
    let answer = wire.run(sql).await;
    if let Some(error) = answer.error {
        return error;
    }
    match answer.rows.first().and_then(|row| row.first()) {
        Some(Some(text)) => text.clone(),
        Some(None) => "NULL".to_string(),
        None => answer.tag.unwrap_or_else(|| "no row".to_string()),
    }
}

/// Runs `sql` on the console of PgBouncer.
async fn console(sql: &str) -> String {
    let admin = connect_to(PORT, "pgbouncer").await;
    match admin.client.simple_query(sql).await {
        Ok(_) => "ok".to_string(),
        Err(error) => error_text(&error),
    }
}

/// Closes every connection of PgBouncer to the database `postgres`, so
/// that the next statements run on new server processes.
async fn fresh_processes() {
    let _ = console("KILL postgres").await;
    let _ = console("RESUME postgres").await;
}

/// `prepare` then `query` of `tokio-postgres`: its first value as text.
async fn prepared(session: &Session, sql: &str) -> String {
    match session.client.prepare(sql).await {
        Err(error) => format!("prepare: {}", error_text(&error)),
        Ok(statement) => match session.client.query(&statement, &[]).await {
            Ok(rows) => rows
                .first()
                .map(|row| match row.try_get::<_, String>(0) {
                    Ok(text) => text,
                    Err(error) => format!("unreadable: {error}"),
                })
                .unwrap_or_else(|| "no row".to_string()),
            Err(error) => format!("query: {}", error_text(&error)),
        },
    }
}

/// The ways (a) and (c) of reading a statement, with the given
/// `max_prepared_statements`: (a) twice, the second `prepare` of the same
/// text on a session that has already run one.
async fn ways(rows: &mut Vec<(String, String)>, setting: &str) {
    fresh_processes().await;
    let session = session().await;
    let sql = "SELECT 'value'::text";
    rows.push((
        format!("{setting}: (a) prepare, first statement"),
        prepared(&session, sql).await,
    ));
    rows.push((
        format!("{setting}: (a) prepare, second statement"),
        prepared(&session, "SELECT 'other'::text").await,
    ));
    let other = self::session().await;
    let _ = other.client.simple_query("SELECT 1").await;
    rows.push((
        format!("{setting}: (a) prepare after a statement of another session"),
        prepared(&session, "SELECT 'third'::text").await,
    ));
    // Prepared in A, then run while another session holds A's process in a
    // transaction: PgBouncer gives A another process.
    let statement = session
        .client
        .prepare("SELECT pg_backend_pid()::text")
        .await;
    let before = first_row(&session.client, "SELECT pg_backend_pid()::text").await;
    let holder = self::session().await;
    let held = holder.client.simple_query("BEGIN; SELECT 1").await.is_ok();
    let answer = match statement {
        Err(error) => format!("prepare: {}", error_text(&error)),
        Ok(statement) => match session.client.query(&statement, &[]).await {
            Ok(rows) => format!("process {}", rows[0].get::<_, String>(0)),
            Err(error) => format!("query: {}", error_text(&error)),
        },
    };
    rows.push((
        format!("{setting}: (a) prepared on process {before}, run while a transaction of another session holds it"),
        format!("{answer} (held: {held})"),
    ));
    let mut switched = wire().await;
    rows.push((
        format!("{setting}: (c) unnamed statement while that process is held"),
        format!(
            "process {}",
            wire_value(&mut switched, "SELECT pg_backend_pid()::text").await
        ),
    ));
    let _ = holder.client.simple_query("ROLLBACK").await;
    drop(holder);
    let mut wire = wire().await;
    rows.push((
        format!("{setting}: (c) unnamed statement"),
        wire_value(&mut wire, sql).await,
    ));
    rows.push((
        format!("{setting}: (c) second unnamed statement"),
        wire_value(&mut wire, "SELECT 'other'::text").await,
    ));
}

/// Everything measured through PgBouncer.
pub async fn pgbouncer() {
    let mut rows: Vec<(String, String)> = Vec::new();
    rows.push(("console: SHOW VERSION".to_string(), {
        let admin = connect_to(PORT, "pgbouncer").await;
        first_row(&admin.client, "SHOW VERSION").await
    }));
    let reset = console("SET max_prepared_statements = 0").await;
    rows.push((
        "console: SET max_prepared_statements = 0".to_string(),
        reset,
    ));

    // Identity and server processes.
    let a = session().await;
    let b = session().await;
    rows.push((
        "server version, application_name".to_string(),
        first_row(&a.client, "SELECT current_setting('server_version') || ' / ' || current_setting('application_name')").await,
    ));
    let pid_a1 = first_row(&a.client, "SELECT pg_backend_pid()::text").await;
    let pid_b = first_row(&b.client, "SELECT pg_backend_pid()::text").await;
    let pid_a2 = first_row(&a.client, "SELECT pg_backend_pid()::text").await;
    rows.push((
        "server process of A, of B, then of A again".to_string(),
        format!("{pid_a1}, {pid_b}, {pid_a2}"),
    ));

    // Settings of a session, outside a transaction.
    let _ = a.client.simple_query("SET work_mem = '77MB'").await;
    rows.push((
        "A: SET work_mem = '77MB', then SHOW work_mem in A".to_string(),
        first_row(&a.client, "SHOW work_mem").await,
    ));
    rows.push((
        "then SHOW work_mem in B".to_string(),
        first_row(&b.client, "SHOW work_mem").await,
    ));
    let _ = a.client.simple_query("RESET work_mem").await;
    let busy = session().await;
    let held = busy
        .client
        .simple_query("BEGIN; SELECT 1")
        .await
        .map(|_| ());
    let c = session().await;
    rows.push((
        "B: SHOW work_mem while A's process is held by a transaction of a third session"
            .to_string(),
        format!(
            "{} (third session: {})",
            first_row(&c.client, "SHOW work_mem").await,
            if held.is_ok() {
                "in a transaction"
            } else {
                "failed"
            }
        ),
    ));
    let _ = busy.client.simple_query("ROLLBACK").await;

    // A temporary table, outside a transaction.
    rows.push((
        "A: CREATE TEMPORARY TABLE measures_temp".to_string(),
        match a
            .client
            .simple_query("CREATE TEMPORARY TABLE measures_temp (x int)")
            .await
        {
            Ok(_) => "ok".to_string(),
            Err(error) => error_text(&error),
        },
    ));
    rows.push((
        "B: SELECT count(*) FROM measures_temp".to_string(),
        first_row(&b.client, "SELECT count(*)::text FROM measures_temp").await,
    ));
    let _ = a
        .client
        .simple_query("DROP TABLE IF EXISTS measures_temp")
        .await;
    let _ = b
        .client
        .simple_query("DROP TABLE IF EXISTS measures_temp")
        .await;

    // A transaction keeps its process.
    let _ = a.client.simple_query("BEGIN").await;
    let in_a = first_row(&a.client, "SELECT pg_backend_pid()::text").await;
    let in_b = first_row(&b.client, "SELECT pg_backend_pid()::text").await;
    let again = first_row(&a.client, "SELECT pg_backend_pid()::text").await;
    let _ = a.client.simple_query("ROLLBACK").await;
    rows.push((
        "in a transaction of A: process of A, of B, of A".to_string(),
        format!("{in_a}, {in_b}, {again}"),
    ));

    // The ways of the protocol.
    ways(&mut rows, "max_prepared_statements = 0").await;
    rows.push((
        "console: SET max_prepared_statements = 200".to_string(),
        console("SET max_prepared_statements = 200").await,
    ));
    ways(&mut rows, "max_prepared_statements = 200").await;
    let _ = console("SET max_prepared_statements = 0").await;

    // Transaction state and notices through the prototype.
    let mut w = wire().await;
    let states: Vec<String> = ["SELECT 1", "BEGIN", "SELECT 1/0", "SELECT 1", "ROLLBACK"]
        .iter()
        .map(|sql| sql.to_string())
        .collect();
    let mut seen = Vec::new();
    for sql in &states {
        seen.push(format!("{sql}: {}", w.run(sql).await.status));
    }
    rows.push((
        "(c) transaction state after each statement".to_string(),
        seen.join("; "),
    ));
    let mut notices = session().await;
    let _ = notices
        .client
        .simple_query("DO $$ BEGIN RAISE NOTICE 'through PgBouncer'; END $$")
        .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    rows.push((
        "notice of RAISE NOTICE".to_string(),
        notices
            .notices
            .try_recv()
            .unwrap_or_else(|_| "none".to_string()),
    ));

    // Cancellation through PgBouncer.
    let mut sleeper = wire().await;
    let cancel = sleeper.canceller(Mode::Disable);
    let canceller = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        cancel.await
    });
    let start = Instant::now();
    let answer = sleeper.run("SELECT pg_sleep(5)").await;
    let elapsed = start.elapsed().as_millis();
    let sent = canceller.await.expect("canceller");
    rows.push((
        "(c) cancel request to PgBouncer, 300 ms into pg_sleep(5)".to_string(),
        format!(
            "{} after {elapsed} ms; request: {}",
            answer.error.unwrap_or_else(|| "not cancelled".to_string()),
            sent.err().unwrap_or_else(|| "sent".to_string())
        ),
    ));
    let token = a.client.cancel_token();
    let canceller = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        token.cancel_query(tokio_postgres::NoTls).await
    });
    let start = Instant::now();
    let answer = a.client.simple_query("SELECT pg_sleep(5)").await;
    let elapsed = start.elapsed().as_millis();
    let sent = canceller.await.expect("canceller");
    rows.push((
        "(a) CancelToken of tokio-postgres, the same".to_string(),
        format!(
            "{} after {elapsed} ms; request: {}",
            answer
                .err()
                .map(|error| error_text(&error))
                .unwrap_or_else(|| "not cancelled".to_string()),
            sent.err()
                .map(|error| error.to_string())
                .unwrap_or_else(|| "sent".to_string())
        ),
    ));

    println!("## PgBouncer 1.26.1, transaction mode, in front of PostgreSQL {SERVER}\n");
    println!("| Case | Answer |\n|---|---|");
    for (case, answer) in rows {
        println!("| {} | {} |", crate::cell(&case), crate::cell(&answer));
    }
    println!();
}
