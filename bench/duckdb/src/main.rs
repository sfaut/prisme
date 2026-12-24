//! Measures of the DuckDB embedded in Prisme, before its connector is written
//! (`docs/roadmaps/DUCKDB.md`, step 0). Each measure runs the library as the
//! connector will, and prints what it does: instances and their clones, a
//! file opened twice in one process, empty and missing files, the name of
//! the catalogs, read-only inherited by an attachment, interruption, the
//! transaction after an error, the outcome of a write, the text of each type
//! (Arrow against DuckDB's own `CAST (... AS VARCHAR)`), the lexical rules,
//! the keywords, the folders allowed with the configuration locked, the
//! extensions, the errors, what the DuckDB dialect of `sqlparser` reads
//! of DuckDB 2.0, and the pragmas, settings and table functions. The results go to
//! `docs/reference/SQL-COMPARISON.md`, section "DuckDB embedded in Prisme".
//!
//! From the root of the repository:
//! `cargo run --release --manifest-path bench/duckdb/Cargo.toml --target-dir target/duckdb-measures`

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use duckdb::arrow::array::Array;
use duckdb::arrow::util::display::{ArrayFormatter, FormatOptions};
use duckdb::{AccessMode, Config, Connection};
use sqlparser::dialect::DuckDbDialect;
use sqlparser::parser::Parser;

mod neo;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("splitting") => return splitting(),
        Some("parser") => return parser_coverage(),
        Some("keywords") => return keywords(&std::env::temp_dir()),
        Some("dialect") => return dialect(),
        Some("pragmas") => return pragmas(),
        Some("literals") => return literals(),
        Some("neo") => {
            let folder = std::env::temp_dir().join(format!("prisme-neo-{}", std::process::id()));
            std::fs::create_dir_all(&folder).expect("temporary folder");
            neo::neo(&folder);
            std::fs::remove_dir_all(&folder).ok();
            return;
        }
        _ => {}
    }
    if let Some(count) = std::env::args()
        .nth(2)
        .filter(|_| std::env::args().nth(1).as_deref() == Some("instances"))
    {
        instances(count.parse().expect("number of instances"));
        return;
    }
    let folder =
        std::env::temp_dir().join(format!("prisme-duckdb-measures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary folder");

    let connection = Connection::open_in_memory().expect("database in memory");
    println!(
        "DuckDB {} (duckdb 1.20001.0, bundled, json, parquet, bundled-icu)",
        connection.version().unwrap_or_default()
    );
    println!("Folder: {}", folder.display());

    clones();
    same_file_twice(&folder);
    empty_and_missing_files(&folder);
    catalog_names(&folder);
    read_only(&folder);
    interruption();
    transaction_after_error();
    write_outcomes();
    errors();
    value_texts();
    lexical_rules();
    keywords(&folder);
    allowed_folders(&folder);
    extensions(&folder);
    copy_of_a_database(&folder);
    parser_coverage();
    autocommit();
    settings_when_locked(&folder);
    lossless_texts();
    sqlite_file_without_autoinstall(&folder);
    progress();
    transaction_identity();
    splitting();
    dialect();
    pragmas();
    literals();

    std::fs::remove_dir_all(&folder).ok();
}

/// Prints one measure: its name and its outcome.
fn report<T: Debug>(name: &str, outcome: duckdb::Result<T>) {
    match outcome {
        Ok(value) => println!("  {name}: ok {value:?}"),
        Err(error) => println!("  {name}: error \"{}\"", one_line(&error.to_string())),
    }
}

/// `text` on one line, for the report.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Path of the file `name` of `folder`.
fn file(folder: &Path, name: &str) -> PathBuf {
    folder.join(name)
}

/// `path` as a literal of DuckDB.
fn literal(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

/// Rows of `sql` on `connection`, each cell as DuckDB writes it in text.
fn texts(connection: &Connection, sql: &str) -> duckdb::Result<Vec<Vec<String>>> {
    let mut statement = connection.prepare(sql)?;
    let mut rows = Vec::new();
    for batch in statement.stream_arrow([])? {
        let batch = batch?;
        for row in 0..batch.num_rows() {
            let mut cells = Vec::new();
            for column in batch.columns() {
                cells.push(arrow_text(column.as_ref(), row));
            }
            rows.push(cells);
        }
    }
    Ok(rows)
}

/// Text of the cell `row` of `array`, by the formatter of Arrow.
fn arrow_text(array: &dyn Array, row: usize) -> String {
    if array.is_null(row) {
        return "NULL".to_string();
    }
    match ArrayFormatter::try_new(array, &FormatOptions::default()) {
        Ok(formatter) => formatter.value(row).to_string(),
        Err(error) => format!("<{error}>"),
    }
}

/// Single value of `sql`, as text.
fn one(connection: &Connection, sql: &str) -> duckdb::Result<String> {
    texts(connection, sql).map(|rows| {
        rows.first()
            .and_then(|row| row.first())
            .cloned()
            .unwrap_or_default()
    })
}

/// Does a clone of a connection see the database in memory of the other,
/// and its temporary tables?
fn clones() {
    println!("\nClones of a connection (try_clone)");
    let first = Connection::open_in_memory().unwrap();
    first
        .execute_batch("CREATE TABLE t (a INTEGER); INSERT INTO t VALUES (1); CREATE TEMP TABLE tt (a INTEGER);")
        .unwrap();
    let second = first.try_clone().unwrap();
    report(
        "table of the clone's database",
        one(&second, "SELECT count(*) FROM t"),
    );
    report(
        "temporary table of the other connection",
        one(&second, "SELECT count(*) FROM tt"),
    );
    first
        .execute_batch("ATTACH ':memory:' AS extra; CREATE TABLE extra.e (a INTEGER);")
        .unwrap();
    report(
        "database attached by the other connection",
        one(&second, "SELECT count(*) FROM extra.e"),
    );
    report(
        "current database of the clone",
        one(&second, "SELECT current_database()"),
    );
    first.execute_batch("USE extra").unwrap();
    report(
        "current database of the clone after USE on the other",
        one(&second, "SELECT current_database()"),
    );
    // A clone of a clone, the first one dropped.
    drop(first);
    report(
        "table after the first connection is dropped",
        one(&second, "SELECT count(*) FROM t"),
    );
}

/// A file opened by two instances of one process.
fn same_file_twice(folder: &Path) {
    println!("\nOne file opened by two instances of one process");
    let path = file(folder, "twice.duckdb");
    {
        let create = Connection::open(&path).unwrap();
        create.execute_batch("CREATE TABLE t (a INTEGER)").unwrap();
    }
    let read_only = || Config::default().access_mode(AccessMode::ReadOnly).unwrap();
    for (name, first, second) in [
        ("read-write, then read-write", false, false),
        ("read-write, then read-only", false, true),
        ("read-only, then read-write", true, false),
        ("read-only, then read-only", true, true),
    ] {
        let open = |read: bool| {
            if read {
                Connection::open_with_flags(&path, read_only())
            } else {
                Connection::open(&path)
            }
        };
        let held = open(first).unwrap();
        let other = open(second);
        report(name, other.as_ref().map(|_| ()).map_err(|e| clone_error(e)));
        if let Ok(other) = other {
            report(
                "  write by the second",
                other.execute("INSERT INTO t VALUES (1)", []),
            );
            report(
                "  rows seen by the first",
                one(&held, "SELECT count(*) FROM t"),
            );
        }
    }
    let held = Connection::open(&path).unwrap();
    let memory = Connection::open_in_memory().unwrap();
    report(
        "ATTACH by another instance while open read-write",
        memory.execute_batch(&format!("ATTACH {} AS other", literal(&path))),
    );
    report(
        "ATTACH by a clone while open as the main database",
        held.try_clone()
            .unwrap()
            .execute_batch(&format!("ATTACH {} AS again", literal(&path))),
    );
}

/// Same error, owned.
fn clone_error(error: &duckdb::Error) -> duckdb::Error {
    duckdb::Error::InvalidParameterName(error.to_string())
}

/// Empty (0 bytes) and missing files.
fn empty_and_missing_files(folder: &Path) {
    println!("\nEmpty and missing files");
    let empty = file(folder, "empty.duckdb");
    std::fs::write(&empty, b"").unwrap();
    let opened = Connection::open(&empty);
    report(
        "open an empty file",
        opened.as_ref().map(|_| ()).map_err(clone_error),
    );
    if let Ok(connection) = opened {
        report(
            "create a table in it",
            connection.execute_batch("CREATE TABLE t (a INTEGER)"),
        );
        drop(connection);
        report(
            "size after closing",
            Ok::<_, duckdb::Error>(std::fs::metadata(&empty).map(|m| m.len()).unwrap_or(0)),
        );
    }
    let missing = file(folder, "missing.duckdb");
    let read_only = Config::default().access_mode(AccessMode::ReadOnly).unwrap();
    report(
        "open a missing file read-only",
        Connection::open_with_flags(&missing, read_only).map(|_| ()),
    );
    report(
        "missing file created by it",
        Ok::<_, duckdb::Error>(missing.exists()),
    );
    let memory = Connection::open_in_memory().unwrap();
    let attached = file(folder, "attached.duckdb");
    report(
        "ATTACH of a missing file",
        memory.execute_batch(&format!("ATTACH {} AS a", literal(&attached))),
    );
    report(
        "file created by the ATTACH",
        Ok::<_, duckdb::Error>(attached.exists()),
    );
    let missing_ro = file(folder, "missing-ro.duckdb");
    report(
        "ATTACH (READ_ONLY) of a missing file",
        memory.execute_batch(&format!("ATTACH {} AS b (READ_ONLY)", literal(&missing_ro))),
    );
    let not_db = file(folder, "text.duckdb");
    std::fs::write(&not_db, b"not a database at all, just some text").unwrap();
    report(
        "open a file that is not a database",
        Connection::open(&not_db).map(|_| ()),
    );
    let sqlite = file(folder, "sqlite.db");
    std::fs::write(&sqlite, b"SQLite format 3\0").unwrap();
    report(
        "open a SQLite header",
        Connection::open(&sqlite).map(|_| ()),
    );
    let directory = folder.join("a-folder");
    std::fs::create_dir_all(&directory).unwrap();
    report("open a folder", Connection::open(&directory).map(|_| ()));
}

/// Names of the catalogs of a file, of a database in memory, and of the
/// aliases.
fn catalog_names(folder: &Path) {
    println!("\nNames of the catalogs");
    let path = file(folder, "shop.duckdb");
    let connection = Connection::open(&path).unwrap();
    report(
        "current database of shop.duckdb",
        one(&connection, "SELECT current_database()"),
    );
    report(
        "current schema",
        one(&connection, "SELECT current_schema()"),
    );
    report(
        "databases",
        texts(
            &connection,
            "SELECT database_name, coalesce(path, ''), type, readonly, internal FROM duckdb_databases() ORDER BY database_oid",
        ),
    );
    let memory = Connection::open_in_memory().unwrap();
    report(
        "current database in memory",
        one(&memory, "SELECT current_database()"),
    );
    let other = file(folder, "other.duckdb");
    for alias in [
        "main",
        "memory",
        "system",
        "temp",
        "Shop2",
        "\"with space\"",
    ] {
        report(
            &format!("ATTACH AS {alias}"),
            memory.execute_batch(&format!(
                "ATTACH {} AS {alias}; DETACH {alias}",
                literal(&other)
            )),
        );
    }
    report(
        "two aliases differing by case",
        memory.execute_batch(&format!(
            "ATTACH {} AS dup; ATTACH ':memory:' AS DUP",
            literal(&other)
        )),
    );
    report(
        "same file under two aliases",
        memory.execute_batch(&format!("ATTACH {} AS dup2", literal(&other))),
    );
    report(
        "DETACH of the current database",
        memory.execute_batch("USE dup; DETACH dup"),
    );
    report(
        "DETACH of the default database",
        memory.execute_batch("USE memory; DETACH memory"),
    );
    report(
        "nested schemas (2.0)",
        memory.execute_batch("CREATE SCHEMA finance; CREATE SCHEMA finance.reports; CREATE TABLE finance.reports.r (a INTEGER)"),
    );
    report(
        "schemas with their parent",
        texts(
            &memory,
            "SELECT database_name, schema_name, coalesce(parent_schema, '') FROM duckdb_schemas() WHERE NOT internal ORDER BY ALL",
        ),
    );
    report("USE catalog.schema", memory.execute_batch("USE dup.main"));
}

/// Read-only instance: its attachments, its writes.
fn read_only(folder: &Path) {
    println!("\nRead-only instance");
    let main = file(folder, "ro-main.duckdb");
    let other = file(folder, "ro-other.duckdb");
    for path in [&main, &other] {
        Connection::open(path)
            .unwrap()
            .execute_batch("CREATE TABLE t (a INTEGER)")
            .unwrap();
    }
    let config = Config::default().access_mode(AccessMode::ReadOnly).unwrap();
    let connection = Connection::open_with_flags(&main, config).unwrap();
    report(
        "write in the main database",
        connection.execute("INSERT INTO t VALUES (1)", []),
    );
    report(
        "ATTACH without READ_ONLY",
        connection.execute_batch(&format!("ATTACH {} AS other", literal(&other))),
    );
    report(
        "readonly of the attachment",
        texts(
            &connection,
            "SELECT database_name, readonly FROM duckdb_databases() WHERE NOT internal",
        ),
    );
    report(
        "write in the attachment",
        connection.execute("INSERT INTO other.t VALUES (1)", []),
    );
    report(
        "ATTACH ':memory:' and write in it",
        connection
            .execute_batch("ATTACH ':memory:' AS scratch; CREATE TABLE scratch.s (a INTEGER)"),
    );
    report(
        "temporary table",
        connection.execute_batch("CREATE TEMP TABLE tt (a INTEGER); INSERT INTO tt VALUES (1)"),
    );
    report(
        "SET access_mode",
        connection.execute_batch("SET access_mode = 'READ_WRITE'"),
    );
    let memory = Connection::open_in_memory().unwrap();
    memory
        .execute_batch(&format!("ATTACH {} AS r (READ_ONLY)", literal(&other)))
        .unwrap();
    report(
        "write in an attachment READ_ONLY",
        memory.execute("INSERT INTO r.t VALUES (1)", []),
    );
}

/// Interruption of a running query from another thread, connection kept.
fn interruption() {
    println!("\nInterruption");
    let connection = Connection::open_in_memory().unwrap();
    let handle = connection.interrupt_handle();
    let interrupter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        handle.interrupt();
    });
    let started = Instant::now();
    let outcome = one(
        &connection,
        "SELECT count(*) FROM range(1000000000000) a, range(1000) b WHERE a.range + b.range < 0",
    );
    report("long query", outcome);
    println!("  stopped after {:?}", started.elapsed());
    interrupter.join().unwrap();
    report("next query", one(&connection, "SELECT 42"));
    // Interruption inside a transaction.
    connection
        .execute_batch("CREATE TABLE t (a INTEGER); BEGIN; INSERT INTO t VALUES (1);")
        .unwrap();
    let handle = connection.interrupt_handle();
    let interrupter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        handle.interrupt();
    });
    report(
        "long query in a transaction",
        one(
            &connection,
            "SELECT count(*) FROM range(1000000000000) WHERE range < 0",
        ),
    );
    interrupter.join().unwrap();
    report(
        "autocommit after it",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    report(
        "rows inserted before it",
        one(&connection, "SELECT count(*) FROM t"),
    );
    report("COMMIT", connection.execute_batch("COMMIT"));
    report(
        "rows after COMMIT",
        one(&connection, "SELECT count(*) FROM t"),
    );
    // Interruption while nothing runs.
    connection.interrupt_handle().interrupt();
    report(
        "query after an idle interruption",
        one(&connection, "SELECT 1"),
    );
    // Interruption during the reading of the batches of a stream.
    let mut statement = connection
        .prepare("SELECT * FROM range(100000000)")
        .unwrap();
    let handle = connection.interrupt_handle();
    let mut stream = statement.stream_arrow([]).unwrap();
    let first = stream.next().map(|batch| batch.map(|b| b.num_rows()));
    handle.interrupt();
    let rest: Vec<_> = stream
        .take(3)
        .map(|batch| batch.map(|b| b.num_rows()))
        .collect();
    println!("  stream: first batch {first:?}, after interruption {rest:?}");
}

/// The transaction after an error (2.0 invalidates it).
fn transaction_after_error() {
    println!("\nTransaction after an error");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE t (a INTEGER PRIMARY KEY)")
        .unwrap();
    report(
        "default_transaction_invalidation_policy",
        one(
            &connection,
            "SELECT current_setting('default_transaction_invalidation_policy')",
        ),
    );
    for failing in [
        "SELECT * FROM missing",
        "INSERT INTO t VALUES (1)",
        "SELECT 1/0::INTEGER // 0",
    ] {
        connection.execute_batch("DELETE FROM t").unwrap();
        connection
            .execute_batch("BEGIN; INSERT INTO t VALUES (1)")
            .unwrap();
        report(
            &format!("failing: {failing}"),
            connection.execute_batch(failing),
        );
        report(
            "  autocommit",
            Ok::<_, duckdb::Error>(connection.is_autocommit()),
        );
        report("  next SELECT", one(&connection, "SELECT count(*) FROM t"));
        report("  COMMIT", connection.execute_batch("COMMIT"));
        report(
            "  autocommit after COMMIT",
            Ok::<_, duckdb::Error>(connection.is_autocommit()),
        );
        connection.execute_batch("ROLLBACK").ok();
        report("  rows kept", one(&connection, "SELECT count(*) FROM t"));
    }
    report(
        "error outside a transaction, then a statement",
        connection
            .execute_batch("SELECT * FROM missing")
            .or_else(|_| connection.execute_batch("SELECT 1")),
    );
    report("BEGIN twice", connection.execute_batch("BEGIN; BEGIN"));
    connection.execute_batch("ROLLBACK").ok();
    report(
        "COMMIT without a transaction",
        connection.execute_batch("COMMIT"),
    );
    report(
        "START TRANSACTION",
        connection.execute_batch("START TRANSACTION; ROLLBACK"),
    );
    report(
        "BEGIN TRANSACTION READ ONLY",
        connection.execute_batch("BEGIN TRANSACTION READ ONLY; INSERT INTO t VALUES (9)"),
    );
    connection.execute_batch("ROLLBACK").ok();
    report("SAVEPOINT", connection.execute_batch("BEGIN; SAVEPOINT s"));
    connection.execute_batch("ROLLBACK").ok();
}

/// The result of a write read as a stream: its columns, its rows.
fn write_outcomes() {
    println!("\nOutcome of a write (stream_arrow)");
    let connection = Connection::open_in_memory().unwrap();
    for sql in [
        "CREATE TABLE t (id INTEGER PRIMARY KEY, label VARCHAR)",
        "INSERT INTO t VALUES (1, 'a'), (2, 'b'), (3, 'c')",
        "INSERT INTO t VALUES (4, 'd') RETURNING id",
        "UPDATE t SET label = label WHERE id <= 2",
        "UPDATE t SET label = 'z' WHERE id > 100",
        "INSERT INTO t VALUES (1, 'x') ON CONFLICT DO UPDATE SET label = 'x'",
        "INSERT OR REPLACE INTO t VALUES (2, 'y')",
        "INSERT OR IGNORE INTO t VALUES (2, 'y'), (5, 'e')",
        "DELETE FROM t WHERE id = 3",
        "TRUNCATE t",
        "CREATE VIEW v AS SELECT 1",
        "SET threads = 2",
        "PRAGMA version",
        "CHECKPOINT",
        "BEGIN",
        "COMMIT",
        "DESCRIBE t",
        "EXPLAIN SELECT 1",
        "SUMMARIZE SELECT 1 AS a",
    ] {
        let mut statement = match connection.prepare(sql) {
            Ok(statement) => statement,
            Err(error) => {
                println!(
                    "  {sql}: prepare error \"{}\"",
                    one_line(&error.to_string())
                );
                continue;
            }
        };
        match statement.stream_arrow([]) {
            Ok(stream) => {
                let schema = stream.get_schema();
                let columns: Vec<String> = schema
                    .fields()
                    .iter()
                    .map(|field| format!("{} {}", field.name(), field.data_type()))
                    .collect();
                let mut rows = Vec::new();
                for batch in stream {
                    match batch {
                        Ok(batch) => {
                            for row in 0..batch.num_rows().min(3) {
                                rows.push(
                                    batch
                                        .columns()
                                        .iter()
                                        .map(|c| arrow_text(c.as_ref(), row))
                                        .collect::<Vec<_>>()
                                        .join("|"),
                                );
                            }
                        }
                        Err(error) => rows.push(format!("error {error}")),
                    }
                }
                println!("  {sql}: columns {columns:?}, rows {rows:?}");
            }
            Err(error) => println!("  {sql}: error \"{}\"", one_line(&error.to_string())),
        }
    }
    report(
        "execute() of an UPDATE",
        connection.execute("UPDATE t SET label = 'k'", []),
    );
}

/// The errors: their code and their message.
fn errors() {
    println!("\nErrors");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE t (a INTEGER PRIMARY KEY, b VARCHAR NOT NULL)")
        .unwrap();
    for sql in [
        "SELECT * FROM missing",
        "SELECT missing FROM t",
        "SELEC 1",
        "INSERT INTO t VALUES (1, 'a'), (1, 'b')",
        "INSERT INTO t VALUES (2, NULL)",
        "SELECT 'abc'::INTEGER",
        "SELECT 1 // 0",
        "SELECT error('custom')",
        "ATTACH 'Z:/nowhere/x.duckdb' AS x",
    ] {
        match connection.execute_batch(sql) {
            Ok(()) => println!("  {sql}: ok"),
            Err(duckdb::Error::DuckDBFailure(code, message)) => println!(
                "  {sql}: code {:?} ({}), message {:?}",
                code.code,
                code.extended_code,
                message.as_deref().map(one_line)
            ),
            Err(other) => println!("  {sql}: other {other:?}"),
        }
    }
    connection
        .execute_batch("SET errors_as_json = true")
        .unwrap();
    report(
        "errors_as_json",
        connection.execute_batch("SELECT * FROM missing"),
    );
}

/// Text of each type: Arrow (type and formatter) against `CAST AS VARCHAR`.
fn value_texts() {
    println!("\nText of the values: Arrow type | Arrow text | CAST AS VARCHAR");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TYPE mood AS ENUM ('sad', 'happy'); SET TimeZone = 'Europe/Paris'")
        .ok();
    for expression in [
        "true",
        "42::TINYINT",
        "-9223372036854775808::BIGINT",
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
        let arrow = connection.prepare(&sql).and_then(|mut statement| {
            let mut stream = statement.stream_arrow([])?;
            let data_type = stream.get_schema().field(0).data_type().to_string();
            let text = match stream.next() {
                Some(Ok(batch)) => arrow_text(batch.column(0).as_ref(), 0),
                Some(Err(error)) => format!("<error {error}>"),
                None => "<no row>".to_string(),
            };
            Ok((data_type, text))
        });
        let cast = one(
            &connection,
            &format!("SELECT CAST(({expression}) AS VARCHAR)"),
        );
        let duck_type = one(&connection, &format!("SELECT typeof({expression})"));
        match arrow {
            Ok((data_type, text)) => println!(
                "  {expression} [{}]: {data_type} | {text} | {}",
                duck_type.unwrap_or_default(),
                cast.unwrap_or_else(|e| format!("<error {}>", one_line(&e.to_string())))
            ),
            Err(error) => println!("  {expression}: error \"{}\"", one_line(&error.to_string())),
        }
    }
    report(
        "arrow_lossless_conversion",
        one(
            &connection,
            "SELECT current_setting('arrow_lossless_conversion')",
        ),
    );
    connection
        .execute_batch("SET arrow_lossless_conversion = true")
        .ok();
    for expression in [
        "'550e8400-e29b-41d4-a716-446655440000'::UUID",
        "123456789012345678901234567890::BIGNUM",
        "'13:45:30+02:00'::TIMETZ",
    ] {
        let sql = format!("SELECT {expression} AS v");
        let arrow = connection.prepare(&sql).and_then(|mut statement| {
            let mut stream = statement.stream_arrow([])?;
            let field = stream.get_schema().field(0).clone();
            let text = match stream.next() {
                Some(Ok(batch)) => arrow_text(batch.column(0).as_ref(), 0),
                Some(Err(error)) => format!("<error {error}>"),
                None => "<no row>".to_string(),
            };
            Ok((
                field.data_type().to_string(),
                field.metadata().clone(),
                text,
            ))
        });
        report(&format!("lossless {expression}"), arrow);
    }
}

/// Lexical rules: comments, quotes, escapes.
fn lexical_rules() {
    println!("\nLexical rules");
    let connection = Connection::open_in_memory().unwrap();
    for sql in [
        "SELECT /* a /* nested */ b */ 1",
        "SELECT 1 --no space after",
        "SELECT 1 # hash",
        "SELECT $$it's$$",
        "SELECT $tag$a $$ b$tag$",
        "SELECT E'a\\nb'",
        "SELECT length('a\\nb')",
        "SELECT 'it''s'",
        "SELECT \"col\" FROM (SELECT 1 AS col)",
        "SELECT `col` FROM (SELECT 1 AS col)",
        "SELECT [col] FROM (SELECT 1 AS col)",
        "SELECT 'a' 'b'",
        "SELECT 'a'\n'b'",
        "SELECT X'FF'",
        "SELECT B'101'",
        "SELECT 1; SELECT 2",
        "FROM range(2)",
        "SELECT 2 ** 3",
        "SELECT 7 // 2",
        "SELECT 'abc' ~ 'b'",
        "SELECT 'abc' ^@ 'a'",
        "SELECT ?",
        "SELECT $1",
        "SELECT $name",
        "SET VARIABLE x = 5; SELECT getvariable('x')",
        "SELECT x -> x + 1",
        "SELECT list_transform([1, 2], lambda x: x + 1)",
    ] {
        match connection.prepare(sql) {
            Ok(mut statement) => match statement.stream_arrow([]) {
                Ok(stream) => {
                    let values: Vec<String> = stream
                        .flatten()
                        .flat_map(|batch| {
                            (0..batch.num_rows())
                                .map(|row| arrow_text(batch.column(0).as_ref(), row))
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    println!("  {sql:?}: {values:?}");
                }
                Err(error) => println!("  {sql:?}: error \"{}\"", one_line(&error.to_string())),
            },
            Err(error) => println!(
                "  {sql:?}: prepare error \"{}\"",
                one_line(&error.to_string())
            ),
        }
    }
}

/// Keywords of the library, written to a file for the keyword file of the
/// dialect.
fn keywords(folder: &Path) {
    println!("\nKeywords");
    let connection = Connection::open_in_memory().unwrap();
    report(
        "count by category",
        texts(
            &connection,
            "SELECT keyword_category, count(*) FROM duckdb_keywords() GROUP BY ALL ORDER BY ALL",
        ),
    );
    if let Ok(rows) = texts(
        &connection,
        "SELECT keyword_name, keyword_category FROM duckdb_keywords() ORDER BY keyword_name",
    ) {
        let text: String = rows
            .iter()
            .map(|row| format!("{}\t{}\n", row[0], row[1]))
            .collect();
        let target = Path::new("target/duckdb-measures/keywords.tsv");
        let written =
            std::fs::write(target, &text).or_else(|_| std::fs::write(folder.join("k.tsv"), &text));
        println!(
            "  {} keywords written to {} ({written:?})",
            rows.len(),
            target.display()
        );
    }
    // Names of the types, for the category `types` of the keyword file.
    if let Ok(rows) = texts(
        &connection,
        "SELECT DISTINCT upper(type_name), logical_type FROM duckdb_types() \
         WHERE database_name = 'system' ORDER BY ALL",
    ) {
        let text: String = rows
            .iter()
            .map(|row| format!("{}\t{}\n", row[0], row[1]))
            .collect();
        let target = Path::new("target/duckdb-measures/types.tsv");
        let written = std::fs::write(target, &text);
        println!(
            "  {} names of types written to {} ({written:?})",
            rows.len(),
            target.display()
        );
    }
    // Words that designate a value, written without parentheses.
    for word in [
        "current_date",
        "current_time",
        "current_timestamp",
        "localtime",
        "localtimestamp",
        "current_catalog",
        "current_schema",
        "current_user",
        "current_role",
        "session_user",
        "user",
        "today",
        "now",
    ] {
        report(word, one(&connection, &format!("SELECT typeof({word})")));
    }
}

/// Folders allowed, external access off, configuration locked.
fn allowed_folders(folder: &Path) {
    println!("\nAllowed folders, external access off, configuration locked");
    let allowed = folder.join("allowed");
    let elsewhere = folder.join("elsewhere");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    for directory in [&allowed, &elsewhere] {
        std::fs::write(directory.join("a.csv"), "x,y\n1,2\n").unwrap();
        std::fs::write(directory.join("b.csv"), "x,y\n3,4\n").unwrap();
    }
    let database = file(folder, "locked.duckdb");
    let connection = Connection::open(&database).unwrap();
    let separator = if cfg!(windows) { "\\" } else { "/" };
    let allowed_text = format!("{}{separator}", allowed.display());
    report(
        "SET allowed_directories",
        connection.execute_batch(&format!("SET allowed_directories = ['{allowed_text}']")),
    );
    report(
        "SET enable_external_access = false",
        connection.execute_batch("SET enable_external_access = false"),
    );
    report(
        "SET lock_configuration = true",
        connection.execute_batch("SET lock_configuration = true"),
    );
    let csv = |directory: &Path, name: &str| directory.join(name).display().to_string();
    report(
        "read_csv in the allowed folder",
        one(
            &connection,
            &format!("SELECT sum(x) FROM read_csv('{}')", csv(&allowed, "a.csv")),
        ),
    );
    report(
        "read_csv elsewhere",
        one(
            &connection,
            &format!(
                "SELECT sum(x) FROM read_csv('{}')",
                csv(&elsewhere, "a.csv")
            ),
        ),
    );
    report(
        "glob in the allowed folder",
        one(
            &connection,
            &format!("SELECT sum(x) FROM read_csv('{}')", csv(&allowed, "*.csv")),
        ),
    );
    report(
        "glob elsewhere",
        one(
            &connection,
            &format!("SELECT count(*) FROM glob('{}')", csv(&elsewhere, "*.csv")),
        ),
    );
    report(
        "relative path",
        one(&connection, "SELECT count(*) FROM read_csv('a.csv')"),
    );
    report(
        "path through ..",
        one(
            &connection,
            &format!(
                "SELECT sum(x) FROM read_csv('{}{separator}..{separator}elsewhere{separator}a.csv')",
                allowed.display()
            ),
        ),
    );
    report(
        "COPY TO in the allowed folder",
        connection.execute_batch(&format!(
            "COPY (SELECT 1 AS a) TO '{}'",
            csv(&allowed, "out.csv")
        )),
    );
    report(
        "COPY TO elsewhere",
        connection.execute_batch(&format!(
            "COPY (SELECT 1 AS a) TO '{}'",
            csv(&elsewhere, "out.csv")
        )),
    );
    report(
        "ATTACH in the allowed folder",
        connection.execute_batch(&format!("ATTACH '{}' AS inside", csv(&allowed, "x.duckdb"))),
    );
    report(
        "ATTACH elsewhere",
        connection.execute_batch(&format!(
            "ATTACH '{}' AS outside",
            csv(&elsewhere, "x.duckdb")
        )),
    );
    report(
        "ATTACH ':memory:'",
        connection.execute_batch("ATTACH ':memory:' AS scratch"),
    );
    report(
        "EXPORT DATABASE elsewhere",
        connection.execute_batch(&format!("EXPORT DATABASE '{}'", csv(&elsewhere, "export"))),
    );
    report(
        "SET enable_external_access = true",
        connection.execute_batch("SET enable_external_access = true"),
    );
    report(
        "SET allowed_directories again",
        connection.execute_batch("SET allowed_directories = ['C:/']"),
    );
    report(
        "SET threads (global, locked)",
        connection.execute_batch("SET threads = 2"),
    );
    report(
        "SET TimeZone (session, locked)",
        connection.execute_batch("SET TimeZone = 'UTC'"),
    );
    report("RESET TimeZone", connection.execute_batch("RESET TimeZone"));
    report(
        "SET SESSION search_path",
        connection.execute_batch("SET SESSION search_path = 'main'"),
    );
    report(
        "PRAGMA enable_progress_bar",
        connection.execute_batch("PRAGMA enable_progress_bar"),
    );
    report(
        "INSTALL httpfs (locked)",
        connection.execute_batch("INSTALL httpfs"),
    );
    report(
        "read of the database's own folder",
        one(&connection, "SELECT current_setting('allowed_directories')"),
    );
    let clone = connection.try_clone().unwrap();
    report(
        "read_csv elsewhere from a clone",
        one(
            &clone,
            &format!(
                "SELECT sum(x) FROM read_csv('{}')",
                csv(&elsewhere, "a.csv")
            ),
        ),
    );
    let config = Config::default()
        .with("allowed_directories", format!("['{allowed_text}']"))
        .and_then(|config| config.enable_external_access(false));
    report(
        "allowed_directories through Config",
        config
            .and_then(|config| Connection::open_in_memory_with_flags(config))
            .map(|_| ()),
    );
}

/// Extensions: folder, those built in, installation, loading.
fn extensions(folder: &Path) {
    println!("\nExtensions");
    let connection = Connection::open_in_memory().unwrap();
    for setting in [
        "extension_directory",
        "autoinstall_known_extensions",
        "autoload_known_extensions",
        "allow_community_extensions",
        "allow_unsigned_extensions",
        "custom_extension_repository",
    ] {
        report(
            setting,
            one(&connection, &format!("SELECT current_setting('{setting}')")),
        );
    }
    report(
        "loaded or installed",
        texts(
            &connection,
            "SELECT extension_name, loaded, installed, install_mode FROM duckdb_extensions() WHERE loaded OR installed ORDER BY ALL",
        ),
    );
    let directory = folder.join("extensions");
    let config = Config::default()
        .with("extension_directory", directory.display().to_string())
        .and_then(|config| config.with("autoinstall_known_extensions", "false"))
        .and_then(|config| config.with("allow_community_extensions", "false"));
    let connection = match config.and_then(Connection::open_in_memory_with_flags) {
        Ok(connection) => connection,
        Err(error) => {
            println!("  open with extension settings: error {error}");
            return;
        }
    };
    report(
        "autoload without autoinstall: read_xlsx",
        one(&connection, "SELECT count(*) FROM read_xlsx('x.xlsx')"),
    );
    report(
        "community repository refused",
        connection.execute_batch("INSTALL h3 FROM community"),
    );
    let started = Instant::now();
    report(
        "INSTALL httpfs (network)",
        connection.execute_batch("INSTALL httpfs"),
    );
    println!("  took {:?}", started.elapsed());
    report("LOAD httpfs", connection.execute_batch("LOAD httpfs"));
    report(
        "files of the folder",
        Ok::<_, duckdb::Error>(
            walk(&directory)
                .into_iter()
                .map(|path| {
                    path.strip_prefix(&directory)
                        .unwrap_or(&path)
                        .display()
                        .to_string()
                })
                .collect::<Vec<_>>(),
        ),
    );
    report(
        "remote parquet through httpfs",
        one(
            &connection,
            "SELECT count(*) FROM read_parquet('https://blobs.duckdb.org/data/taxi_2019_04.parquet') LIMIT 1",
        ),
    );
    report(
        "SET lock, then LOAD json",
        connection.execute_batch("SET lock_configuration = true; LOAD json"),
    );
}

/// Files under `directory`.
fn walk(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(walk(&path));
            } else {
                found.push(path);
            }
        }
    }
    found
}

/// Copy of a database in memory into a new file.
fn copy_of_a_database(folder: &Path) {
    println!("\nCopy of a database in memory into a file");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE t AS SELECT range AS a FROM range(1000); CREATE VIEW v AS SELECT * FROM t; CREATE SEQUENCE s; CREATE MACRO m(x) AS x + 1;")
        .unwrap();
    let target = file(folder, "copy.duckdb");
    report(
        "ATTACH, COPY FROM DATABASE, DETACH",
        connection.execute_batch(&format!(
            "ATTACH {} AS copy; COPY FROM DATABASE memory TO copy; DETACH copy",
            literal(&target)
        )),
    );
    let reopened = Connection::open(&target).unwrap();
    report(
        "objects of the copy",
        texts(
            &reopened,
            "SELECT 'table', table_name FROM duckdb_tables() UNION ALL SELECT 'view', view_name FROM duckdb_views() WHERE NOT internal UNION ALL SELECT 'sequence', sequence_name FROM duckdb_sequences() UNION ALL SELECT 'macro', function_name FROM duckdb_functions() WHERE NOT internal ORDER BY ALL",
        ),
    );
    let existing = file(folder, "existing.duckdb");
    Connection::open(&existing)
        .unwrap()
        .execute_batch("CREATE TABLE x (a INTEGER)")
        .unwrap();
    report(
        "COPY FROM DATABASE into an existing database",
        connection.execute_batch(&format!(
            "ATTACH {} AS ex; COPY FROM DATABASE memory TO ex; DETACH ex",
            literal(&existing)
        )),
    );
}

/// What the DuckDB dialect of `sqlparser` 0.64 reads of DuckDB 2.0.
fn parser_coverage() {
    println!("\nsqlparser 0.64, DuckDbDialect");
    for sql in [
        "SELECT 1",
        "FROM t",
        "FROM t SELECT a",
        "SELECT * FROM t LIMIT 10",
        "SELECT * EXCLUDE (a) FROM t",
        "SELECT * REPLACE (a + 1 AS a) FROM t",
        "SELECT COLUMNS('a.*') FROM t",
        "SELECT a FROM t GROUP BY ALL ORDER BY ALL",
        "SELECT {'a': 1}",
        "SELECT [1, 2][1]",
        "SELECT MAP {'a': 1}",
        "SELECT list_transform([1], lambda x: x + 1)",
        "SELECT $x",
        "SELECT getvariable('x')",
        "SET VARIABLE x = 1",
        "SELECT * FROM t1 ASOF JOIN t2 USING (k, ts)",
        "SELECT * FROM t1 POSITIONAL JOIN t2",
        "PIVOT t ON a USING sum(b)",
        "UNPIVOT t ON a, b INTO NAME n VALUE v",
        "SELECT * FROM read_csv('a.csv')",
        "SELECT * FROM 'data.parquet'",
        "CREATE TABLE t AS FROM 'x.csv'",
        "CREATE TABLE t (a INTEGER PRIMARY KEY, b VARCHAR DEFAULT 'x')",
        "CREATE OR REPLACE TABLE t (a INTEGER)",
        "CREATE TEMP TABLE t (a INTEGER)",
        "CREATE SEQUENCE s START 1",
        "CREATE MACRO m(x) AS x + 1",
        "CREATE MACRO tm(n) AS TABLE SELECT * FROM range(n)",
        "CREATE TYPE mood AS ENUM ('a', 'b')",
        "CREATE SCHEMA s",
        "CREATE SCHEMA cat.s",
        "CREATE SCHEMA finance.reports",
        "CREATE INDEX i ON t (a)",
        "CREATE TRIGGER g AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (NEW.a)",
        "CREATE SECRET (TYPE s3, KEY_ID 'k', SECRET 's')",
        "CREATE PERSISTENT SECRET my (TYPE s3, KEY_ID 'k', SECRET 's')",
        "DROP SECRET my",
        "COMMENT ON TABLE t IS 'x'",
        "COMMENT ON COLUMN t.a IS 'x'",
        "ALTER TABLE t ADD COLUMN c INTEGER",
        "ALTER TABLE t RENAME TO u",
        "INSERT INTO t VALUES (1)",
        "INSERT INTO t BY NAME SELECT 1 AS a",
        "INSERT OR REPLACE INTO t VALUES (1)",
        "INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING",
        "INSERT INTO t VALUES (1) RETURNING *",
        "UPDATE t SET a = 1 FROM u WHERE t.a = u.a",
        "DELETE FROM t USING u WHERE t.a = u.a",
        "MERGE INTO t USING u ON t.a = u.a WHEN MATCHED THEN UPDATE SET a = 1",
        "WITH d AS (DELETE FROM t RETURNING *) SELECT * FROM d",
        "TRUNCATE t",
        "ATTACH 'x.duckdb' AS x",
        "ATTACH 'x.duckdb' AS x (READ_ONLY)",
        "ATTACH IF NOT EXISTS 'x.duckdb' AS x",
        "ATTACH 'host=h' AS p (TYPE postgres)",
        "ATTACH 'ducklake:x.ducklake' AS l (DATA_PATH 'd')",
        "DETACH x",
        "DETACH DATABASE IF EXISTS x",
        "USE x",
        "USE x.main",
        "CONNECT 'quack:host' AS r",
        "INSTALL httpfs",
        "INSTALL h3 FROM community",
        "FORCE INSTALL httpfs",
        "LOAD httpfs",
        "UPDATE EXTENSIONS",
        "PRAGMA version",
        "PRAGMA table_info('t')",
        "PRAGMA enable_progress_bar",
        "CALL pragma_version()",
        "SET threads = 4",
        "SET GLOBAL threads = 4",
        "SET SESSION TimeZone = 'UTC'",
        "RESET threads",
        "SHOW TABLES",
        "SHOW ALL TABLES",
        "SHOW threads",
        "DESCRIBE t",
        "DESCRIBE SELECT 1",
        "SUMMARIZE t",
        "SUMMARIZE SELECT 1",
        "EXPLAIN SELECT 1",
        "EXPLAIN ANALYZE SELECT 1",
        "COPY t TO 'x.parquet' (FORMAT parquet)",
        "COPY t FROM 'x.csv'",
        "COPY (SELECT 1) TO 'x.csv'",
        "COPY FROM DATABASE a TO b",
        "EXPORT DATABASE 'dir' (FORMAT parquet)",
        "IMPORT DATABASE 'dir'",
        "CHECKPOINT",
        "FORCE CHECKPOINT",
        "CHECKPOINT x",
        "VACUUM",
        "VACUUM ANALYZE t",
        "ANALYZE",
        "BEGIN",
        "BEGIN TRANSACTION",
        "COMMIT",
        "ROLLBACK",
        "ABORT",
        "PREPARE p AS SELECT $1",
        "EXECUTE p(1)",
        "DEALLOCATE p",
        "SELECT * FROM t QUALIFY row_number() OVER () = 1",
        "SELECT * FROM t USING SAMPLE 10%",
        "SELECT a FROM t NEAREST JOIN u",
        "SELECT * FROM t FETCH FIRST 5 ROWS ONLY",
        "SELECT 1 AS a WINDOW w AS (ORDER BY 1)",
        "SELECT 'a' ~ 'b'",
        "SELECT 7 // 2",
        "SELECT 2 ** 3",
        "SELECT x::INTEGER[]",
        "SELECT a.b.c.d FROM t",
        "SELECT * FROM range(10)",
        "SELECT * FROM generate_series(1, 3) AS g(i)",
        "SELECT * FROM (VALUES (1), (2)) v(a)",
        "VALUES (1), (2)",
        "SELECT unnest([1, 2])",
        "SELECT struct_pack(a := 1)",
        "SELECT 1 /* a /* nested */ b */",
        "SELECT $$text$$",
    ] {
        let outcome = Parser::parse_sql(&DuckDbDialect {}, sql);
        match outcome {
            Ok(statements) => println!(
                "  ok   {sql}  =>  {}",
                statements
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Err(error) => println!("  FAIL {sql}  =>  {error}"),
        }
    }
}

/// `is_autocommit` along a transaction.
fn autocommit() {
    println!("\nis_autocommit along a transaction");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE t (a INTEGER PRIMARY KEY)")
        .unwrap();
    report(
        "before BEGIN",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    connection.execute_batch("BEGIN").unwrap();
    report(
        "after BEGIN",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    connection
        .execute_batch("INSERT INTO t VALUES (1)")
        .unwrap();
    report(
        "after an INSERT",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    report(
        "failing INSERT",
        connection.execute_batch("INSERT INTO t VALUES (1)"),
    );
    report(
        "after the error",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    report(
        "current_setting of the transaction",
        one(&connection, "SELECT 1").map(|_| ()),
    );
    report("ROLLBACK", connection.execute_batch("ROLLBACK"));
    report(
        "after ROLLBACK",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
    connection.execute_batch("BEGIN").unwrap();
    let clone = connection.try_clone().unwrap();
    report(
        "clone, while the other is in a transaction",
        Ok::<_, duckdb::Error>(clone.is_autocommit()),
    );
    connection.execute_batch("COMMIT").unwrap();
    report(
        "after COMMIT",
        Ok::<_, duckdb::Error>(connection.is_autocommit()),
    );
}

/// Settings a session can still change once the configuration is locked.
fn settings_when_locked(folder: &Path) {
    println!("\nSettings once the configuration is locked");
    let connection = Connection::open(file(folder, "locked2.duckdb")).unwrap();
    connection
        .execute_batch("SET TimeZone = 'UTC'; SET lock_configuration = true")
        .unwrap();
    report(
        "TimeZone kept from before the lock",
        one(&connection, "SELECT current_setting('TimeZone')"),
    );
    for setting in [
        "SET search_path = 'main'",
        "SET schema = 'main'",
        "SET TimeZone = 'Europe/Paris'",
        "SET Calendar = 'gregorian'",
        "SET default_collation = 'nocase'",
        "SET errors_as_json = true",
        "SET enable_progress_bar = true",
        "SET explain_output = 'all'",
        "SET profiling_mode = 'detailed'",
        "SET enable_profiling = 'json'",
        "SET preserve_insertion_order = false",
        "SET default_order = 'desc'",
        "SET max_expression_depth = 2000",
        "SET arrow_lossless_conversion = true",
        "SET VARIABLE x = 1",
        "USE memory",
        "SET threads = 1",
        "SET memory_limit = '1GB'",
        "SET temp_directory = 'x'",
        "SET lock_configuration = false",
    ] {
        report(setting, connection.execute_batch(setting));
    }
    report(
        "settings with a scope",
        texts(
            &connection,
            "SELECT scope, count(*) FROM duckdb_settings() GROUP BY ALL ORDER BY ALL",
        ),
    );
    let clone = connection.try_clone().unwrap();
    report(
        "clone: SET search_path",
        clone.execute_batch("SET search_path = 'main'"),
    );
    let config = Config::default().with("allowed_directories", "C:/");
    report("Config allowed_directories = C:/", config.map(|_| ()));
    let config = Config::default().with("lock_configuration", "true");
    report(
        "Config lock_configuration, then SET TimeZone",
        config
            .and_then(Connection::open_in_memory_with_flags)
            .and_then(|c| c.execute_batch("SET TimeZone = 'UTC'")),
    );
}

/// Arrow with `arrow_lossless_conversion`: types, texts.
fn lossless_texts() {
    println!("\nArrow, lossless conversion: type | metadata | Arrow text");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("SET arrow_lossless_conversion = true; SET TimeZone = 'UTC'")
        .unwrap();
    for expression in [
        "340282366920938463463374607431768211455::UHUGEINT",
        "170141183460469231731687303715884105727::HUGEINT",
        "42::VARIANT",
        "'POINT (1 2)'::GEOMETRY",
        "'101'::BIT",
        "INTERVAL '1 year 2 months 3 days 04:05:06.789'",
        "TIMESTAMPTZ '2026-12-02 13:45:30+00'",
        "'infinity'::DATE",
        "'infinity'::TIMESTAMP",
        "'happy'::VARCHAR::ENUM('sad', 'happy')",
        "union_value(num := 2)::UNION(num INTEGER, str VARCHAR)",
    ] {
        let sql = format!("SELECT {expression} AS v");
        let outcome = connection.prepare(&sql).and_then(|mut statement| {
            let mut stream = statement.stream_arrow([])?;
            let field = stream.get_schema().field(0).clone();
            let text = match stream.next() {
                Some(Ok(batch)) => arrow_text(batch.column(0).as_ref(), 0),
                Some(Err(error)) => format!("<error {error}>"),
                None => "<no row>".to_string(),
            };
            Ok(format!(
                "{} | {:?} | {text}",
                field.data_type(),
                field.metadata().get("ARROW:extension:metadata")
            ))
        });
        report(expression, outcome);
    }
    report(
        "materialized value_to_string path: duckdb_value_varchar of UHUGEINT",
        Ok::<_, duckdb::Error>(materialized_text(
            &connection,
            "SELECT 340282366920938463463374607431768211455::UHUGEINT, 42::VARIANT, '13:45:30+02:00'::TIMETZ, [1, NULL]",
        )),
    );
}

/// Texts of the first row of `sql`, by `duckdb_value_varchar` of a
/// materialized result (DuckDB's own writing of each value).
fn materialized_text(connection: &Connection, sql: &str) -> Vec<String> {
    use duckdb::ffi;
    use std::ffi::{CStr, CString};
    let _ = connection;
    unsafe {
        let mut database: ffi::duckdb_database = std::ptr::null_mut();
        let mut raw: ffi::duckdb_connection = std::ptr::null_mut();
        let memory = CString::new(":memory:").unwrap();
        if ffi::duckdb_open(memory.as_ptr(), &mut database) != ffi::DuckDBSuccess
            || ffi::duckdb_connect(database, &mut raw) != ffi::DuckDBSuccess
        {
            return vec!["<open failed>".to_string()];
        }
        let query = CString::new(sql).unwrap();
        let mut result: ffi::duckdb_result = std::mem::zeroed();
        let mut texts = Vec::new();
        if ffi::duckdb_query(raw, query.as_ptr(), &mut result) == ffi::DuckDBSuccess {
            let columns = ffi::duckdb_column_count(&mut result);
            for column in 0..columns {
                let text = ffi::duckdb_value_varchar(&mut result, column, 0);
                texts.push(if text.is_null() {
                    "NULL".to_string()
                } else {
                    let owned = CStr::from_ptr(text).to_string_lossy().into_owned();
                    ffi::duckdb_free(text.cast());
                    owned
                });
            }
        } else {
            let error = ffi::duckdb_result_error(&mut result);
            texts.push(CStr::from_ptr(error).to_string_lossy().into_owned());
        }
        ffi::duckdb_destroy_result(&mut result);
        ffi::duckdb_disconnect(&mut raw);
        ffi::duckdb_close(&mut database);
        texts
    }
}

/// A SQLite file opened by DuckDB, automatic installation off.
fn sqlite_file_without_autoinstall(folder: &Path) {
    println!("\nA SQLite file opened by DuckDB");
    let path = file(folder, "real-sqlite.db");
    std::fs::write(&path, b"SQLite format 3\0").unwrap();
    let config = Config::default()
        .with(
            "extension_directory",
            folder.join("no-extensions").display().to_string(),
        )
        .and_then(|config| config.with("autoinstall_known_extensions", "false"));
    report(
        "open, automatic installation off",
        config
            .and_then(|config| Connection::open_with_flags(&path, config))
            .map(|connection| one(&connection, "SELECT current_database()").unwrap_or_default()),
    );
    let connection = Connection::open_in_memory().unwrap();
    report(
        "ATTACH of a SQLite file (default settings)",
        connection
            .execute_batch(&format!("ATTACH {} AS s", literal(&path)))
            .and_then(|()| {
                texts(
                    &connection,
                    "SELECT database_name, type FROM duckdb_databases() WHERE database_name = 's'",
                )
            }),
    );
}

/// Progress of a running query, read from another thread.
fn progress() {
    println!("\nProgress of a query");
    let connection = Connection::open_in_memory().unwrap();
    report("tracking on", connection.set_query_progress_tracking(true));
    let handle = connection.progress_handle();
    let reader = thread::spawn(move || {
        let mut seen = Vec::new();
        for _ in 0..8 {
            thread::sleep(Duration::from_millis(150));
            let progress = handle.query_progress();
            seen.push(format!(
                "{:?}/{}/{}",
                progress.percentage(),
                progress.rows_processed(),
                progress.total_rows_to_process()
            ));
        }
        seen
    });
    report(
        "long aggregate",
        one(
            &connection,
            "SELECT count(*) FROM range(3000000000) WHERE range % 7 = 0",
        ),
    );
    println!("  progress seen: {:?}", reader.join().unwrap());
}

/// What tells an open transaction without `is_autocommit` (which `duckdb`
/// 1.20001 always answers true): the identifier of the transaction.
fn transaction_identity() {
    println!("\nIdentifier of the transaction");
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch("CREATE TABLE t (a INTEGER PRIMARY KEY)")
        .unwrap();
    let id = |connection: &Connection| one(connection, "SELECT txid_current()");
    report("autocommit, first", id(&connection));
    report("autocommit, second", id(&connection));
    connection.execute_batch("BEGIN").unwrap();
    report("in a transaction, first", id(&connection));
    report("in a transaction, second", id(&connection));
    connection.execute_batch("INSERT INTO t VALUES (1)").ok();
    connection.execute_batch("INSERT INTO t VALUES (1)").ok();
    report("aborted transaction", id(&connection));
    connection.execute_batch("ROLLBACK").unwrap();
    report("after ROLLBACK", id(&connection));
    let clone = connection.try_clone().unwrap();
    connection.execute_batch("BEGIN").unwrap();
    report("clone while the other is in a transaction", id(&clone));
    report("the other", id(&connection));
    connection.execute_batch("ROLLBACK").unwrap();
    // A streaming result dropped before its end, inside a transaction.
    connection
        .execute_batch("BEGIN; INSERT INTO t VALUES (5)")
        .unwrap();
    {
        let mut statement = connection.prepare("SELECT * FROM range(10000000)").unwrap();
        let mut stream = statement.stream_arrow([]).unwrap();
        let _ = stream.next();
    }
    report(
        "after a read dropped in a transaction",
        one(&connection, "SELECT count(*) FROM t"),
    );
    {
        let mut statement = connection
            .prepare("INSERT INTO t SELECT range + 10 FROM range(100000) RETURNING a")
            .unwrap();
        let mut stream = statement.stream_arrow([]).unwrap();
        let _ = stream.next();
    }
    report(
        "after a write dropped in a transaction",
        one(&connection, "SELECT count(*) FROM t"),
    );
    connection.execute_batch("ROLLBACK").ok();
    {
        let mut statement = connection
            .prepare("INSERT INTO t SELECT range + 10 FROM range(100000) RETURNING a")
            .unwrap();
        let mut stream = statement.stream_arrow([]).unwrap();
        let _ = stream.next();
    }
    report(
        "rows after a write dropped in autocommit",
        one(&connection, "SELECT count(*) FROM t"),
    );
}

/// Opens `count` instances, each on a file of its own with a table of a
/// million rows read once, then waits 20 seconds, for the memory and the
/// threads of the process to be read from outside
/// (`duckdb-measures instances <count>`).
fn instances(count: usize) {
    let folder =
        std::env::temp_dir().join(format!("prisme-duckdb-instances-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let mut held = Vec::new();
    for index in 0..count {
        let connection = Connection::open(folder.join(format!("i{index}.duckdb"))).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE t AS SELECT range AS a, range::VARCHAR AS b FROM range(1000000)",
            )
            .unwrap();
        one(&connection, "SELECT sum(a), count(DISTINCT b) FROM t").unwrap();
        held.push(connection);
    }
    println!("ready {count} {}", std::process::id());
    thread::sleep(Duration::from_secs(20));
    drop(held);
    std::fs::remove_dir_all(&folder).ok();
}

/// Where DuckDB ends a statement: the value of a text whose separator stands
/// in a string, a name or a comment (`prepare` runs the statements before
/// the last one of a text, so a value split there would fail or differ).
/// Then the body of a trigger.
fn splitting() {
    println!(
        "
Splitting"
    );
    let connection = Connection::open_in_memory().unwrap();
    for sql in [
        "SELECT 'a;b'",
        "SELECT $$a;b$$",
        "SELECT $t$a;$$;b$t$",
        "SELECT $T$a;b$T$",
        "SELECT $t1$a;b$t1$",
        "SELECT 1 /* a /* ; */ ; */",
        "SELECT E'\\';'",
        "SELECT e'\\';'",
        "SELECT 'a\\'",
        "SELECT E'a' 'b'",
        "SELECT \"a;b\" FROM (SELECT 1 AS \"a;b\")",
        "SELECT 1 AS a$b",
        "SELECT 1 AS a$b$c",
        "SELECT 1 AS x$$",
        "SELECT 1 AS E",
        "SELECT 1 AS e1",
    ] {
        match connection.prepare(sql) {
            Ok(mut statement) => match statement.stream_arrow([]) {
                Ok(stream) => {
                    let values: Vec<String> = stream
                        .flatten()
                        .flat_map(|batch| {
                            (0..batch.num_rows())
                                .map(|row| arrow_text(batch.column(0).as_ref(), row))
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    println!("  {sql:?}: {values:?}");
                }
                Err(error) => println!("  {sql:?}: error \"{}\"", one_line(&error.to_string())),
            },
            Err(error) => println!(
                "  {sql:?}: prepare error \"{}\"",
                one_line(&error.to_string())
            ),
        }
    }
    report(
        "tables",
        connection.execute_batch("CREATE TABLE t (a INTEGER); CREATE TABLE log (a INTEGER)"),
    );
    for trigger in [
        "CREATE TRIGGER g AFTER INSERT ON t FOR EACH ROW BEGIN INSERT INTO log VALUES (1); INSERT INTO log VALUES (2); END",
        "CREATE TRIGGER h AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (10)",
        "CREATE TRIGGER j AFTER INSERT ON t FOR EACH ROW INSERT INTO log VALUES (NEW.a + 10)",
        "CREATE TRIGGER k AFTER INSERT ON t FOR EACH STATEMENT INSERT INTO log VALUES (100)",
        "CREATE TRIGGER i AFTER INSERT ON t FOR EACH ROW BEGIN SELECT CASE WHEN true THEN 1 END; END",
    ] {
        report(trigger, connection.execute_batch(trigger));
    }
    report(
        "rows of log after one insert",
        connection
            .execute_batch("INSERT INTO t VALUES (0)")
            .and_then(|_| texts(&connection, "SELECT list(a ORDER BY a) FROM log")),
    );
    report(
        "duckdb_triggers()",
        texts(&connection, "SELECT * FROM duckdb_triggers()"),
    );
}

/// What the dialect of Prisme needs: which statements that return rows take
/// a `LIMIT` after them, and where a table named in the catalog `temp` goes.
fn dialect() {
    println!("\nDialect");
    let connection = Connection::open_in_memory().unwrap();
    report(
        "tables",
        connection.execute_batch(
            "CREATE TABLE t (a INTEGER, b INTEGER); INSERT INTO t VALUES (1, 2), (3, 4), (5, 6)",
        ),
    );
    for sql in [
        "VALUES (1), (2), (3) LIMIT 1",
        "SELECT 1 UNION ALL VALUES (2), (3) LIMIT 1",
        "FROM t LIMIT 1",
        "FROM t SELECT a LIMIT 1",
        "DESCRIBE t LIMIT 1",
        "SHOW TABLES LIMIT 1",
        "SUMMARIZE t LIMIT 1",
        "SUMMARIZE SELECT * FROM t LIMIT 1",
        "PIVOT t ON a USING sum(b) LIMIT 1",
        "UNPIVOT t ON a, b INTO NAME n VALUE v LIMIT 1",
        "CALL range(5) LIMIT 1",
        "PRAGMA table_info('t') LIMIT 1",
        "EXPLAIN SELECT 1 LIMIT 1",
        "SELECT * FROM t USING SAMPLE 2 ROWS LIMIT 1",
        "SELECT * FROM t USING SAMPLE 50% (bernoulli) WHERE a > 0 LIMIT 1",
        "SELECT * FROM t WHERE a > 0 USING SAMPLE 50% (bernoulli, 3) LIMIT 1",
        "SELECT * FROM t USING SAMPLE reservoir(2 ROWS) REPEATABLE (1) ORDER BY a LIMIT 1",
        "SELECT * FROM t TABLESAMPLE 50% LIMIT 1",
        "SELECT * FROM t TABLESAMPLE reservoir(2 ROWS) LIMIT 1",
        "SELECT * FROM t AS x ASOF JOIN t AS y ON x.a >= y.a LIMIT 1",
        "SELECT * FROM t AS x ASOF LEFT JOIN t AS y USING (a) LIMIT 1",
        "SELECT * FROM t AS x LEFT ASOF JOIN t AS y USING (a) LIMIT 1",
        "SELECT 2 ** 3 ** 2",
        "SELECT -2 ** 2",
        "SELECT 2 * 3 ** 2",
        "WITH x AS (DELETE FROM t WHERE a = 5 RETURNING *) SELECT * FROM x",
        "WITH x AS (INSERT INTO t VALUES (7, 8) RETURNING *) SELECT * FROM x",
        "SELECT * FROM (DELETE FROM t WHERE a = 3 RETURNING *)",
        "SELECT count(*) FROM t",
        "MERGE INTO t USING (SELECT 1 AS a, 9 AS b) AS s ON t.a = s.a WHEN MATCHED THEN UPDATE SET b = s.b WHEN NOT MATCHED THEN INSERT VALUES (s.a, s.b)",
        "MERGE INTO t USING (SELECT 1 AS a) AS s ON t.a = s.a WHEN MATCHED THEN DELETE",
        "MERGE INTO t USING (SELECT 1 AS a) AS s ON t.a = s.a WHEN NOT MATCHED BY SOURCE THEN DELETE",
        "SELECT count(*) FROM t",
    ] {
        report(sql, texts(&connection, sql).map(|rows| rows.len()));
    }
    for sql in [
        "CREATE TABLE temp.t1 (a INTEGER)",
        "CREATE TABLE temp.main.t2 (a INTEGER)",
        "CREATE TEMP TABLE t3 (a INTEGER)",
        "CREATE TABLE main.t4 (a INTEGER)",
        "CREATE SCHEMA temp.s",
        "CREATE VIEW temp.v1 AS SELECT 1",
        "CREATE TEMP VIEW v2 AS SELECT 1",
        "CREATE TEMP SEQUENCE q1",
        "CREATE TEMP MACRO m1(x) AS x",
    ] {
        report(sql, connection.execute_batch(sql));
    }
    report(
        "where they went",
        texts(
            &connection,
            "SELECT database_name, schema_name, table_name, temporary FROM duckdb_tables() \
             UNION ALL SELECT database_name, schema_name, view_name, temporary FROM duckdb_views() \
             WHERE NOT internal ORDER BY ALL",
        ),
    );
    report(
        "SELECT FROM t3, temp.t3, temp.main.t3",
        texts(
            &connection,
            "SELECT (FROM t3), (FROM temp.t3), (FROM temp.main.t3)",
        ),
    );
}

/// The pragmas of the library, with their parameters, and what a few forms
/// do: a pragma with a value against `SET`, an unknown pragma, `CALL` of a
/// pragma.
fn pragmas() {
    println!("\nPragmas");
    let connection = Connection::open_in_memory().unwrap();
    report(
        "pragma functions (name, parameters)",
        texts(
            &connection,
            "SELECT function_name, list_aggr(parameter_types, 'string_agg', ', ') \
             FROM duckdb_functions() WHERE function_type = 'pragma' ORDER BY 1, 2",
        ),
    );
    match texts(
        &connection,
        "SELECT name, scope, input_type FROM duckdb_settings() ORDER BY name",
    ) {
        Ok(rows) => {
            println!("  settings: {} (name, scope, type)", rows.len());
            for row in rows {
                println!("    {}", row.join("	"));
            }
        }
        Err(error) => println!("  settings: error {error}"),
    }
    for sql in [
        "PRAGMA threads = 3",
        "SELECT current_setting('threads')",
        "PRAGMA threads(2)",
        "SELECT current_setting('threads')",
        "PRAGMA threads",
        "PRAGMA no_such_pragma",
        "PRAGMA no_such_pragma = 1",
        "PRAGMA enable_progress_bar",
        "SELECT current_setting('enable_progress_bar')",
        "PRAGMA disable_progress_bar",
        "PRAGMA enable_profiling",
        "SELECT current_setting('enable_profiling')",
        "PRAGMA disable_profiling",
        "PRAGMA version",
        "PRAGMA database_size",
        "PRAGMA show_tables",
        "CALL pragma_version()",
        "PRAGMA enable_external_access = false",
        "SELECT current_setting('enable_external_access')",
    ] {
        report(sql, texts(&connection, sql));
    }
    table_functions();
}

/// The table functions of the library, and which of them write: `query`
/// runs a text, `checkpoint` writes the file.
fn table_functions() {
    println!(
        "
Table functions"
    );
    let connection = Connection::open_in_memory().unwrap();
    report(
        "table functions",
        texts(
            &connection,
            "SELECT DISTINCT function_name FROM duckdb_functions()              WHERE function_type = 'table' ORDER BY 1",
        )
        .map(|rows| rows.into_iter().map(|row| row[0].clone()).collect::<Vec<_>>().join(" ")),
    );
    report(
        "scalar functions that may act",
        texts(
            &connection,
            "SELECT DISTINCT function_name FROM duckdb_functions()              WHERE function_type IN ('scalar', 'aggregate', 'macro')              AND regexp_matches(function_name, 'write|execute|set|checkpoint|log|exec|nextval|seed|secret|extension|resource|file|attach|install|load')              ORDER BY 1",
        )
        .map(|rows| rows.into_iter().map(|row| row[0].clone()).collect::<Vec<_>>().join(" ")),
    );
    report(
        "table",
        connection.execute_batch("CREATE TABLE t (a INTEGER)"),
    );
    for sql in [
        "SELECT * FROM query('INSERT INTO t VALUES (1) RETURNING *')",
        "SELECT * FROM query('SELECT 1')",
        "SELECT * FROM query_table('t')",
        "SELECT count(*) FROM t",
        "CALL checkpoint()",
        "CALL force_checkpoint()",
        "SELECT * FROM checkpoint()",
        "CALL enable_logging()",
        "CALL disable_logging()",
        "CALL truncate_duckdb_logs()",
        "SELECT * FROM json_execute_serialized_sql('x')",
        "SELECT nextval('s')",
        "SELECT * FROM query('WITH x AS (INSERT INTO t VALUES (2) RETURNING *) SELECT * FROM x')",
        "SELECT * FROM query('SELECT * FROM (DELETE FROM t RETURNING *)')",
        "SELECT count(*) FROM t",
        "SELECT * FROM query('SELECT ' || '1')",
        "CREATE SEQUENCE s",
        "BEGIN TRANSACTION READ ONLY",
        "SELECT nextval('s')",
        "ROLLBACK",
        "SELECT * FROM duckdb_external_resource_types()",
        "SELECT * FROM duckdb_external_resources()",
    ] {
        report(sql, texts(&connection, sql));
    }
}

/// The literals a CTE of a result writes for DuckDB (`web/src/components/result/cte.ts`):
/// rows of `VALUES`, typed dates and times, bytes, JSON, floats, and the
/// backslash in a string.
fn literals() {
    println!(
        "
Literals"
    );
    let connection = Connection::open_in_memory().unwrap();
    for sql in [
        "WITH t (a, b) AS (VALUES (1, 'x'), (2, 'y')) SELECT ALL a, b FROM t",
        "WITH t (a) AS (VALUES ROW (1)) SELECT a FROM t",
        "SELECT DATE '2024-01-02', TIMESTAMP '2024-01-02 03:04:05.123456', TIME '03:04:05'",
        "SELECT typeof(DATE '2024-01-02'), typeof(TIMESTAMP '2024-01-02 03:04:05'), typeof(TIME '03:04:05')",
        "SELECT DATE '2024-00-00'",
        "SELECT X'FF00', typeof(X'FF00')",
        "SELECT x'616263'",
        "SELECT '\\xFF\\x00'::BLOB, typeof('\\xFF\\x00'::BLOB)",
        "SELECT CAST('{\"a\": 1}' AS JSON), typeof(CAST('{\"a\": 1}' AS JSON))",
        "SELECT 1.5E0, typeof(1.5E0), 1.5, typeof(1.5)",
        "SELECT 'a\\b', length('a\\b'), 'it''s'",
        "SELECT _binary'abc'",
        "SELECT b'101'",
    ] {
        report(sql, texts(&connection, sql));
    }
    println!("\nIndexes");
    report(
        "tables",
        connection.execute_batch(
            "CREATE SCHEMA s; CREATE TABLE s.t (a INTEGER PRIMARY KEY, b INTEGER UNIQUE, c INTEGER)",
        ),
    );
    for sql in [
        "CREATE INDEX i1 ON s.t (c)",
        "CREATE UNIQUE INDEX i2 ON s.t (c)",
        "CREATE INDEX s.i3 ON t (c)",
        "CREATE INDEX memory.s.i4 ON memory.s.t (c)",
        "SELECT database_name, schema_name, index_name, is_unique, is_primary, sql FROM duckdb_indexes() ORDER BY index_name",
        "SELECT constraint_type, constraint_name FROM duckdb_constraints() WHERE table_name = 't'",
        "ALTER INDEX s.i1 RENAME TO j1",
        "REINDEX s.i1",
        "DROP INDEX s.i1",
        "DROP INDEX memory.s.i2",
        "SELECT index_name FROM duckdb_indexes() ORDER BY index_name",
    ] {
        report(sql, texts(&connection, sql));
    }
}
