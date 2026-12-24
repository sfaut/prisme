//! Measures of `duckdb-neo`, the crate of DuckDB's C interface v2, against
//! what the DuckDB connector needs from it (`docs/roadmaps/DUCKDB.md`, decision
//! 38): the text of each value read from the data chunks
//! (`duckdb_v2_value_to_string`) against `CAST (... AS VARCHAR)`, the types
//! of a result, its statement and result types, the interruption of a
//! statement executed step by step, a write with `RETURNING` given up before
//! its end, the codes of the errors, the connections of an instance, two
//! instances on one file, read-only, and the progress of a running query
//! (`QueryProgressTracker`).
//!
//! From the root of the repository:
//! `cargo run --release --manifest-path bench/duckdb/Cargo.toml --target-dir target/duckdb-measures -- neo`

use std::fmt::Debug;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use duckdb_neo::connection::Connection;
use duckdb_neo::environment::{Environment, StorageLocation};
use duckdb_neo::instance::{AttachBuilder, InstanceBuilder};
use duckdb_neo::query_progress::QueryProgressTracker;
use duckdb_neo::query_result::QueryResultStep;
use duckdb_neo::vector::Unknown;
use duckdb_neo::{Error, Parameters};

/// Runs every measure of `duckdb-neo`, its files in `folder`.
pub fn neo(folder: &Path) {
    let environment = Environment::new().expect("environment");
    let instance = environment
        .open(StorageLocation::InMemory)
        .expect("instance in memory");
    let connection = instance.connect().expect("connection");
    println!(
        "\nduckdb-neo 0.20001.0 (bundled-json, bundled-parquet, bundled-icu): DuckDB {}",
        first_text(&connection, "SELECT version()")
            .ok()
            .flatten()
            .unwrap_or_default()
    );
    value_texts(&connection);
    statement_and_result_types(&connection);
    interruption(&connection);
    returning_given_up(&connection);
    errors(&connection);
    instances(&environment, folder);
    progress(&instance);
}

/// Prints one measure: its name and its outcome.
fn report<T: Debug>(name: &str, outcome: Result<T, Error>) {
    match outcome {
        Ok(value) => println!("  {name}: {value:?}"),
        Err(error) => println!(
            "  {name}: error {:?} \"{}\"",
            error.code,
            one_line(&error.message)
        ),
    }
}

/// `text` on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text of the first value of the first row of `sql`, by
/// `duckdb_v2_value_to_string`, `None` for NULL.
fn first_text(connection: &Connection, sql: &str) -> Result<Option<String>, Error> {
    let mut result = connection.query(sql, Parameters::None)?;
    let Some(chunk) = result.next_chunk()? else {
        return Ok(None);
    };
    let value = chunk.get_vector_at::<Unknown>(0)?.get_value_slow(0)?;
    if value.is_null()? {
        return Ok(None);
    }
    Ok(Some(value.dbg_string()?))
}

/// Text of each value read from a data chunk, against DuckDB's own text.
fn value_texts(connection: &Connection) {
    println!("\nText of the values: type | value_to_string | CAST AS VARCHAR | same");
    connection
        .execute(
            "CREATE TYPE mood AS ENUM ('sad', 'happy')",
            Parameters::None,
        )
        .ok();
    connection
        .execute("SET TimeZone = 'Europe/Paris'", Parameters::None)
        .ok();
    for expression in [
        "true",
        "42::TINYINT",
        "(-9223372036854775808)::BIGINT",
        "18446744073709551615::UBIGINT",
        "170141183460469231731687303715884105727::HUGEINT",
        "340282366920938463463374607431768211455::UHUGEINT",
        "123.4500::DECIMAL(10,4)",
        "12345678901234567890.123456789::DECIMAL(38,9)",
        "1.5::FLOAT",
        "0.1::DOUBLE",
        "1e20::DOUBLE",
        "1e-7::DOUBLE",
        "3.141592653589793::DOUBLE",
        "'nan'::DOUBLE",
        "'inf'::DOUBLE",
        "1.5e300::DOUBLE",
        "'é ü 漢'::VARCHAR",
        "'\\xFF\\x00\\x41'::BLOB",
        "'101'::BIT",
        "DATE '2026-12-02'",
        "DATE '-0044-03-15'",
        "'infinity'::DATE",
        "TIME '13:45:30.123456'",
        "'13:45:30+02:00'::TIMETZ",
        "TIMESTAMP '2026-12-02 13:45:30.123456'",
        "TIMESTAMP_S '2026-12-02 13:45:30'",
        "TIMESTAMP_MS '2026-12-02 13:45:30.123'",
        "TIMESTAMP_NS '2026-12-02 13:45:30.123456789'",
        "TIMESTAMPTZ '2026-12-02 13:45:30+00'",
        "INTERVAL '1 year 2 months 3 days 04:05:06.789'",
        "'550e8400-e29b-41d4-a716-446655440000'::UUID",
        "'happy'::mood",
        "[1, 2, NULL]",
        "['a', 'b''c']",
        "[1, 2, 3]::INTEGER[3]",
        "{'a': 1, 'b': 'x'}",
        "MAP {'k': 1, 'l': 2}",
        "union_value(num := 2)::UNION(num INTEGER, str VARCHAR)",
        "'{\"a\": [1, 2]}'::JSON",
        "123456789012345678901234567890123456789012345678901234567890::BIGNUM",
        "42::VARIANT",
        "{'a': [1, 2]}::VARIANT",
        "'POINT (1 2)'::GEOMETRY",
        "NULL",
        "[[1, 2], [3]]",
        "{'nested': {'x': [1.5, NULL]}}",
    ] {
        let sql = format!("SELECT {expression} AS v");
        let typed = connection
            .query(sql.as_str(), Parameters::None)
            .and_then(|result| {
                let schema = result.schema()?;
                let (_, logical) = schema.get(0)?;
                Ok(format!("{:?} {}", logical.id()?, logical.to_text()?))
            });
        let text = first_text(connection, &sql);
        let cast = first_text(
            connection,
            &format!("SELECT CAST(({expression}) AS VARCHAR)"),
        );
        match (typed, text, cast) {
            (Ok(typed), Ok(text), Ok(cast)) => println!(
                "  {expression}: {typed} | {} | {} | {}",
                text.as_deref().unwrap_or("NULL"),
                cast.as_deref().unwrap_or("NULL"),
                text == cast
            ),
            (typed, text, cast) => println!(
                "  {expression}: {:?} | {:?} | {:?}",
                typed.map_err(|e| one_line(&e.message)),
                text.map_err(|e| one_line(&e.message)),
                cast.map_err(|e| one_line(&e.message))
            ),
        }
    }
}

/// Statement type and result type of each kind of statement.
fn statement_and_result_types(connection: &Connection) {
    println!("\nStatement type | result type");
    for sql in [
        "CREATE TABLE kinds (a INTEGER)",
        "INSERT INTO kinds VALUES (1), (2)",
        "INSERT INTO kinds VALUES (3) RETURNING a",
        "UPDATE kinds SET a = a + 1",
        "DELETE FROM kinds WHERE a = 4 RETURNING *",
        "SELECT * FROM kinds",
        "FROM kinds",
        "EXPLAIN SELECT 1",
        "DESCRIBE kinds",
        "SUMMARIZE kinds",
        "PRAGMA version",
        "CALL duckdb_settings()",
        "SET threads = 4",
        "BEGIN",
        "COMMIT",
        "COPY kinds TO '/dev/null'",
        "CHECKPOINT",
        "DROP TABLE kinds",
    ] {
        let outcome = connection
            .query(sql, Parameters::None)
            .and_then(|mut result| {
                let types = (result.statement_type()?, result.result_type()?);
                let changed = result.drain()?;
                Ok((types.0, types.1, changed))
            });
        report(sql, outcome);
    }
}

/// A long statement executed step by step, interrupted from another thread.
fn interruption(connection: &Connection) {
    println!("\nInterruption, step by step");
    let handle = connection.interrupt_handle();
    let interrupter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        handle.interrupt()
    });
    let started = Instant::now();
    let outcome = connection
        .query(
            "SELECT count(*) FROM range(1000000000000) a, range(1000) b WHERE a.range + b.range < 0",
            Parameters::None,
        )
        .and_then(|mut result| {
            let mut steps = 0_u64;
            loop {
                steps += 1;
                match result.step()? {
                    QueryResultStep::Waiting => result.wait()?,
                    QueryResultStep::Chunk(_) => {}
                    QueryResultStep::Finished => return Ok(format!("finished after {steps} steps")),
                    QueryResultStep::Canceled => return Ok(format!("canceled after {steps} steps")),
                }
            }
        });
    report("long query", outcome);
    println!("  stopped after {:?}", started.elapsed());
    report("interrupt", interrupter.join().unwrap());
    report("next query", first_text(connection, "SELECT 42"));
    let handle = connection.interrupt_handle();
    report("interrupt while idle", handle.interrupt());
}

/// A write with `RETURNING` whose result is dropped after its first chunk,
/// against one drained, and one whose result is never read.
fn returning_given_up(connection: &Connection) {
    println!("\nWrite with RETURNING given up before its end (rows kept / 100000)");
    let count = || first_text(connection, "SELECT count(*) FROM given_up");
    connection
        .execute("CREATE TABLE given_up (i BIGINT)", Parameters::None)
        .unwrap();
    let insert = "INSERT INTO given_up SELECT range FROM range(100000) RETURNING i";

    let first_chunk = connection
        .query(insert, Parameters::None)
        .and_then(|mut result| {
            let rows = result
                .next_chunk()?
                .map(|chunk| chunk.row_count())
                .transpose()?;
            drop(result);
            Ok(rows)
        });
    report(
        "first chunk read, result dropped: rows of the chunk",
        first_chunk,
    );
    report("  rows kept", count());

    connection
        .execute("DELETE FROM given_up", Parameters::None)
        .unwrap();
    let never_read = connection.query(insert, Parameters::None).map(drop);
    report("result never read, dropped", never_read);
    report("  rows kept", count());

    connection
        .execute("DELETE FROM given_up", Parameters::None)
        .unwrap();
    let drained = connection
        .query(insert, Parameters::None)
        .and_then(|mut result| result.drain());
    report("result drained: changed rows", drained);
    report("  rows kept", count());

    connection
        .execute("DELETE FROM given_up", Parameters::None)
        .unwrap();
    let plain = connection
        .query(
            "INSERT INTO given_up SELECT range FROM range(100000)",
            Parameters::None,
        )
        .map(drop);
    report("plain INSERT, result dropped unread", plain);
    report("  rows kept", count());

    let inside = connection.execute("BEGIN", Parameters::None).and_then(|_| {
        connection.execute("DELETE FROM given_up", Parameters::None)?;
        let result = connection.query(insert, Parameters::None)?;
        drop(result);
        let kept = first_text(connection, "SELECT count(*) FROM given_up")?;
        connection.execute("COMMIT", Parameters::None)?;
        Ok(kept)
    });
    report(
        "inside a transaction, dropped unread: rows before COMMIT",
        inside,
    );
    report("  rows after COMMIT", count());
    report(
        "  ROLLBACK of the aborted transaction",
        connection.execute("ROLLBACK", Parameters::None),
    );
    report("  rows after ROLLBACK", count());

    let read = connection.execute("BEGIN", Parameters::None).and_then(|_| {
        connection.execute("INSERT INTO given_up VALUES (1)", Parameters::None)?;
        let mut result = connection.query("SELECT * FROM range(10000000)", Parameters::None)?;
        result.next_chunk()?;
        drop(result);
        let kept = first_text(connection, "SELECT count(*) FROM given_up")?;
        connection.execute("COMMIT", Parameters::None)?;
        Ok(kept)
    });
    report(
        "inside a transaction, a read dropped after its first chunk: rows before COMMIT",
        read,
    );
    connection.execute("ROLLBACK", Parameters::None).ok();
    report("  rows after COMMIT", count());

    let unread = connection.execute("BEGIN", Parameters::None).and_then(|_| {
        connection.execute("DELETE FROM given_up", Parameters::None)?;
        let result = connection.query("SELECT * FROM range(10000000)", Parameters::None)?;
        drop(result);
        connection.execute("COMMIT", Parameters::None)?;
        Ok(())
    });
    report(
        "inside a transaction, a read dropped unread, then COMMIT",
        unread,
    );
    connection.execute("ROLLBACK", Parameters::None).ok();
    report("  rows after COMMIT", count());
}

/// Code and message of each kind of error.
fn errors(connection: &Connection) {
    println!("\nErrors: code | message");
    connection
        .execute(
            "CREATE TABLE unique_t (a INTEGER PRIMARY KEY)",
            Parameters::None,
        )
        .unwrap();
    connection
        .execute("INSERT INTO unique_t VALUES (1)", Parameters::None)
        .unwrap();
    for sql in [
        "SELECT * FROM missing_table",
        "SELECT missing_column FROM unique_t",
        "SELEC 1",
        "INSERT INTO unique_t VALUES (1)",
        "SELECT 1 / 0::INTEGER",
        "SELECT 'x'::INTEGER",
        "SELECT * FROM read_csv('C:/missing/file.csv')",
        "ATTACH 'C:/missing/folder/db.duckdb'",
        "LOAD spatial_missing",
        "SET missing_setting = 1",
    ] {
        let outcome = connection
            .query(sql, Parameters::None)
            .and_then(|mut result| result.drain());
        report(sql, outcome);
    }
}

/// Connections of one instance; two instances of one environment on the same
/// file; read-only; the name of the main catalog.
fn instances(environment: &Environment, folder: &Path) {
    println!("\nInstances");
    let shared = environment.open(StorageLocation::InMemory).unwrap();
    let first = shared.connect().unwrap();
    let second = shared.connect().unwrap();
    first
        .execute(
            "CREATE TABLE seen (a INTEGER); INSERT INTO seen VALUES (1)",
            Parameters::None,
        )
        .ok();
    first
        .execute("CREATE TABLE seen (a INTEGER)", Parameters::None)
        .ok();
    first
        .execute("INSERT INTO seen VALUES (1)", Parameters::None)
        .ok();
    report(
        "second connection of the instance sees the table of the first",
        first_text(&second, "SELECT count(*) FROM seen"),
    );
    report(
        "name of the main catalog in memory",
        first_text(&first, "SELECT current_database()"),
    );

    let path = folder.join("neo_shop.duckdb");
    let path = path.to_string_lossy().into_owned();
    let writer = environment.open(StorageLocation::OnDisk(path.clone()));
    report(
        "instance on a new file",
        writer.as_ref().map(|_| ()).map_err(Clone::clone),
    );
    if let Ok(writer) = &writer {
        let connection = writer.connect().unwrap();
        report(
            "name of the main catalog of the file",
            first_text(&connection, "SELECT current_database()"),
        );
        connection
            .execute("CREATE TABLE t (a INTEGER)", Parameters::None)
            .unwrap();
    }
    let again = environment.open(StorageLocation::OnDisk(path.clone()));
    report(
        "second instance of the environment on the same file",
        again.as_ref().map(|_| ()).map_err(Clone::clone),
    );
    if let (Ok(_), Ok(again)) = (&writer, &again) {
        report(
            "second instance sees the table of the first",
            first_text(&again.connect().unwrap(), "SELECT count(*) FROM t"),
        );
    }
    let other_environment = Environment::new().unwrap();
    report(
        "instance of another environment on the same file",
        other_environment
            .open(StorageLocation::OnDisk(path.clone()))
            .map(|_| ()),
    );
    report("instances of the environment", environment.instance_count());
    drop(again);
    drop(writer);

    let read_only = InstanceBuilder::new()
        .option("access_mode", "READ_ONLY")
        .build(environment)
        .and_then(|instance| {
            instance
                .attach(AttachBuilder::new(StorageLocation::OnDisk(path.clone())).make_default())?;
            let connection = instance.connect()?;
            let read = first_text(&connection, "SELECT count(*) FROM t")?;
            let refused = connection
                .execute("INSERT INTO t VALUES (1)", Parameters::None)
                .map_err(|error| one_line(&error.message));
            Ok((read, refused))
        });
    report("read-only instance: read, write", read_only);

    let aliased = Instance::named(environment, &path, "shop");
    report("main database attached under an alias", aliased);
}

/// Opening of an instance whose main database has another name.
struct Instance;

impl Instance {
    /// Name of the current catalog of an instance whose default database is
    /// the file at `path`, attached as `alias`.
    fn named(environment: &Environment, path: &str, alias: &str) -> Result<Option<String>, Error> {
        let instance = InstanceBuilder::new().build(environment)?;
        instance.attach(
            AttachBuilder::new(StorageLocation::OnDisk(path.to_string()))
                .alias(alias)
                .make_default(),
        )?;
        first_text(&instance.connect()?, "SELECT current_database()")
    }
}

/// Progress of a running query (`QueryProgressTracker`), read from another
/// thread every 150 ms while the result is read step by step: an aggregate,
/// a filter under a limit read slowly, a scan read slowly, a write, an
/// aggregate of a table, a plan DuckDB cannot estimate; then a second
/// connection of the instance, without a tracker of its own, and with one.
fn progress(instance: &duckdb_neo::instance::Instance) {
    println!(
        "
Progress of a query (percentage(rows processed/total), none: no estimate)"
    );
    let connection = instance.connect().expect("connection");
    let tracker = QueryProgressTracker::new(&connection).expect("tracker");
    report("idle, before any query", tracker.snapshot());
    watch(
        &connection,
        &tracker,
        "long aggregate",
        "SELECT count(*) FROM range(3000000000) WHERE range % 7 = 0",
        0,
    );
    watch(
        &connection,
        &tracker,
        "filter under LIMIT 1001, chunks read every 100 ms",
        "SELECT * FROM range(3000000000) WHERE range % 1000003 = 0 LIMIT 1001",
        100,
    );
    watch(
        &connection,
        &tracker,
        "scan read slowly",
        "SELECT * FROM range(20000000)",
        1,
    );
    watch(
        &connection,
        &tracker,
        "CREATE TABLE AS",
        "CREATE TABLE big AS SELECT range AS a, range % 97 AS b FROM range(400000000)",
        0,
    );
    watch(
        &connection,
        &tracker,
        "aggregate of a table",
        "SELECT b, count(*), sum(a) FROM big GROUP BY b",
        0,
    );
    watch(
        &connection,
        &tracker,
        "recursive CTE",
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3000000) SELECT count(*) FROM r",
        0,
    );
    report("idle, after the queries", tracker.snapshot());
    let other = instance.connect().expect("second connection");
    let untracked = QueryProgressTracker::new(&connection).expect("tracker of the first");
    watch(
        &other,
        &untracked,
        "second connection, read by the tracker of the first",
        "SELECT count(*) FROM range(3000000000) WHERE range % 7 = 0",
        0,
    );
    let own = QueryProgressTracker::new(&other).expect("tracker of the second");
    watch(
        &other,
        &own,
        "second connection, its own tracker",
        "SELECT count(*) FROM range(3000000000) WHERE range % 7 = 0",
        0,
    );
}

/// Runs `sql` on `connection`, reading its result step by step (a pause of
/// `pause_ms` after each chunk), while another thread reads `tracker` every
/// 150 ms; prints what it read.
fn watch(
    connection: &Connection,
    tracker: &QueryProgressTracker,
    name: &str,
    sql: &str,
    pause_ms: u64,
) {
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ended = done.clone();
    let reader_tracker = tracker.clone();
    let reader = thread::spawn(move || {
        let mut seen = Vec::new();
        while !ended.load(std::sync::atomic::Ordering::Relaxed) && seen.len() < 60 {
            thread::sleep(Duration::from_millis(150));
            seen.push(snapshot(&reader_tracker));
        }
        seen
    });
    let started = Instant::now();
    let outcome = connection
        .query(sql, Parameters::None)
        .and_then(|mut result| {
            let mut chunks = 0_u64;
            loop {
                match result.step()? {
                    QueryResultStep::Waiting => result.wait()?,
                    QueryResultStep::Chunk(_) => {
                        chunks += 1;
                        if pause_ms > 0 {
                            thread::sleep(Duration::from_millis(pause_ms));
                        }
                    }
                    QueryResultStep::Finished | QueryResultStep::Canceled => return Ok(chunks),
                }
            }
        });
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let seen = reader.join().unwrap();
    println!(
        "  {name}, {:?}, chunks {:?}:",
        started.elapsed(),
        outcome.map_err(|error| error.message)
    );
    println!("    {}", collapse(&seen).join(" "));
    println!("    after it: {}", snapshot(tracker));
}

/// One reading of `tracker`.
fn snapshot(tracker: &QueryProgressTracker) -> String {
    match tracker.snapshot() {
        Ok(Some(progress)) => format!(
            "{:.1}%({}/{})",
            progress.percentage, progress.rows_processed, progress.total_rows
        ),
        Ok(None) => "none".to_string(),
        Err(error) => format!("error({})", one_line(&error.message)),
    }
}

/// `readings`, each run of equal readings written once with its count.
fn collapse(readings: &[String]) -> Vec<String> {
    let mut runs: Vec<(String, usize)> = Vec::new();
    for reading in readings {
        match runs.last_mut() {
            Some((last, count)) if last == reading => *count += 1,
            _ => runs.push((reading.clone(), 1)),
        }
    }
    runs.into_iter()
        .map(|(reading, count)| {
            if count == 1 {
                reading
            } else {
                format!("{reading}x{count}")
            }
        })
        .collect()
}
