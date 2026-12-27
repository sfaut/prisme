use std::path::PathBuf;

use super::*;
use crate::columns::{ColumnTypeInfo, TypeFamily};

/// First migration, as the server gives it.
const MIGRATION: &str = include_str!("../../../../server/migrations/notebooks/0001_results.sql");

/// Folder of a test, deleted with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("prisme-results-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("Ventes 2026 (§42).duckdb")
    }

    fn open(&self) -> ResultFile {
        ResultFile::open(&self.file(), &[MIGRATION]).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn column(name: &str, family: TypeFamily, type_name: &str) -> ResultColumn {
    ResultColumn {
        name: name.to_string(),
        type_info: ColumnTypeInfo {
            family,
            name: type_name.to_string(),
            origin: None,
        },
    }
}

fn cells(values: &[&str]) -> Vec<Vec<Cell>> {
    let mut rows: Vec<Vec<Cell>> = values
        .iter()
        .map(|value| vec![Some(value.to_string())])
        .collect();
    rows.push(vec![None]);
    rows
}

/// Type that keeps `values`, a column of `engine`, once written one chunk per
/// value then read again; the texts read must be `expected`.
fn kept(
    file: &ResultFile,
    engine: Engine,
    family: TypeFamily,
    type_name: &str,
    values: &[&str],
    expected: &[&str],
) -> String {
    let columns = [column("c", family, type_name)];
    let mut writer = file.write("t", 1, engine, &columns).unwrap();
    for row in cells(values) {
        writer.write(&[row]).unwrap();
    }
    let table = ResultTable::partial("t");
    let read = file.rows(&table, engine, &columns, 0, 100).unwrap();
    assert_eq!(read, cells(expected), "{engine:?} {type_name}");
    file.columns(&table).unwrap().remove(0).1
}

#[test]
fn keeps_every_type_and_gives_back_its_texts() {
    use Engine::*;
    use TypeFamily::*;
    let folder = Folder::new("types");
    let file = folder.open();
    let cases: &[(Engine, TypeFamily, &str, &[&str], &str)] = &[
        (Mysql, Integer, "TINYINT(1)", &["1", "-128"], "TINYINT"),
        (
            Mysql,
            Integer,
            "MEDIUMINT UNSIGNED",
            &["16777215"],
            "UINTEGER",
        ),
        (
            Mysql,
            Integer,
            "BIGINT UNSIGNED",
            &["18446744073709551615"],
            "UBIGINT",
        ),
        (
            Mysql,
            Decimal,
            "DECIMAL(10,2)",
            &["1.50", "-0.05"],
            "DECIMAL(10,2)",
        ),
        (
            Mysql,
            Decimal,
            "DECIMAL(65,30)",
            &["1.500000000000000000000000000000"],
            "DECIMAL(38,30)",
        ),
        (Mysql, Float, "FLOAT", &["0.1", "16777200", "3"], "FLOAT"),
        (
            Mysql,
            Float,
            "DOUBLE",
            &["0.1", "100000000000000000000", "0.0000001"],
            "DOUBLE",
        ),
        (Mysql, Bit, "BIT(8)", &["00000111"], "BIT"),
        (Mysql, Date, "DATE", &["2026-12-26", "9999-12-31"], "DATE"),
        (Mysql, Time, "TIME", &["23:59:59"], "TIME"),
        (
            Mysql,
            Time,
            "TIME(6)",
            &["12:00:00.500000", "12:00:00.000000"],
            "TIME",
        ),
        (
            Mysql,
            Datetime,
            "DATETIME(3)",
            &["2026-12-26 10:00:00.000", "2026-12-26 10:00:00.120"],
            "TIMESTAMP",
        ),
        (
            Mysql,
            Datetime,
            "TIMESTAMP",
            &["2026-12-26 10:00:00"],
            "TIMESTAMP",
        ),
        (Mysql, Year, "YEAR", &["2026"], "USMALLINT"),
        (Mysql, Json, "JSON", &["{\"a\": [1, 2.50]}"], "JSON"),
        (Mysql, Binary, "BLOB", &["0x", "0x00FF61"], "BLOB"),
        (
            Mysql,
            Text,
            "VARCHAR(10)",
            &["", "l'été 🌞", "a\0b", "NULL"],
            "VARCHAR",
        ),
        (Postgresql, Boolean, "boolean", &["t", "f"], "BOOLEAN"),
        (
            Postgresql,
            Decimal,
            "numeric(10,2)",
            &["1.50", "0.00"],
            "DECIMAL(10,2)",
        ),
        (
            Postgresql,
            Decimal,
            "numeric",
            &["12.50", "3.00"],
            "DECIMAL(38,2)",
        ),
        (
            Postgresql,
            Float,
            "double precision",
            &["NaN", "Infinity", "-Infinity", "0.1"],
            "DOUBLE",
        ),
        (Postgresql, Float, "real", &["0.1"], "FLOAT"),
        (
            Postgresql,
            Datetime,
            "timestamp without time zone",
            &["2026-12-26 10:00:00.5", "2026-12-26 10:00:00"],
            "TIMESTAMP",
        ),
        (
            Postgresql,
            Interval,
            "interval",
            &["1 year 2 mons 3 days 04:05:06.5", "1 mon"],
            "INTERVAL",
        ),
        (
            Postgresql,
            Uuid,
            "uuid",
            &["a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11"],
            "UUID",
        ),
        (Postgresql, List, "integer[]", &["{1,2}"], "VARCHAR"),
        (
            Clickhouse,
            Integer,
            "UInt256",
            &["115792089237316195423570985008687907853269984665640564039457584007913129639935"],
            "BIGNUM",
        ),
        (
            Clickhouse,
            Integer,
            "Nullable(Int128)",
            &["-170141183460469231731687303715884105728"],
            "HUGEINT",
        ),
        (
            Clickhouse,
            Integer,
            "SimpleAggregateFunction(sum, UInt64)",
            &["1"],
            "UBIGINT",
        ),
        (
            Clickhouse,
            Decimal,
            "Decimal(18, 4)",
            &["1.5", "20", "0.0001"],
            "DECIMAL(18,4)",
        ),
        (
            Clickhouse,
            Datetime,
            "DateTime64(3, 'UTC')",
            &["2026-12-26 10:00:00.120"],
            "TIMESTAMP",
        ),
        (
            Clickhouse,
            Datetime,
            "DateTime64(9)",
            &["2026-12-26 10:00:00.123456789"],
            "TIMESTAMP_NS",
        ),
        (
            Clickhouse,
            Float,
            "Float64",
            &["nan", "inf", "1", "0.5"],
            "DOUBLE",
        ),
        (Clickhouse, Boolean, "Bool", &["true", "false"], "BOOLEAN"),
        (Sqlite, Integer, "INTEGER", &["1"], "BIGINT"),
        (
            Sqlite,
            Decimal,
            "DECIMAL(10,5)",
            &["1", "1.5", "2.25"],
            "DECIMAL(38,2)",
        ),
        (Sqlite, Boolean, "BOOLEAN", &["1", "0"], "BOOLEAN"),
        (Duckdb, Float, "DOUBLE", &["1.0", "0.1", "nan"], "DOUBLE"),
        (
            Duckdb,
            Integer,
            "UHUGEINT",
            &["340282366920938463463374607431768211455"],
            "UHUGEINT",
        ),
        (
            Duckdb,
            List,
            "INTEGER[]",
            &["[1, NULL, 3]", "[]"],
            "INTEGER[]",
        ),
        (
            Duckdb,
            Map,
            "MAP(VARCHAR, INTEGER)",
            &["{k=1}"],
            "MAP(VARCHAR, INTEGER)",
        ),
        (
            Duckdb,
            Union,
            "UNION(n INTEGER, s VARCHAR)",
            &["1"],
            "VARCHAR",
        ),
        (
            Duckdb,
            Interval,
            "INTERVAL",
            &["1 year 2 months"],
            "INTERVAL",
        ),
        (
            Duckdb,
            Datetime,
            "TIMESTAMP_S",
            &["2026-12-26 10:00:00"],
            "TIMESTAMP_S",
        ),
        (
            Duckdb,
            Enum,
            "ENUM('a', 'b')",
            &["a", "b"],
            "ENUM('a', 'b')",
        ),
        (Duckdb, Other, "somewhere", &["x"], "VARCHAR"),
    ];
    for (engine, family, name, values, sql_type) in cases {
        let found = kept(&file, *engine, *family, name, values, values);
        assert_eq!(found, *sql_type, "{engine:?} {name}");
    }
}

/// The nested values of DuckDB, whose texts it writes and reads itself: a
/// value whose text it would read otherwise stays a text.
#[test]
fn keeps_the_nested_values_of_duckdb() {
    let folder = Folder::new("nested");
    let file = folder.open();
    let cases = [
        (
            "STRUCT(a INTEGER, b VARCHAR)",
            "{'a': 1, 'b': 'it''s, \"x\"'}",
        ),
        ("VARCHAR[]", "['a, b', '', NULL, 'NULL', '[1]']"),
        ("MAP(VARCHAR, DOUBLE)", "MAP {'k = 1': 1e20}"),
        ("STRUCT(a DATE[])[]", "[{'a': [DATE '2026-12-26']}]"),
    ];
    for (sql_type, value) in cases {
        let connection = file.connect().unwrap();
        let read = |sql: &str| texts(&connection, sql, &[]).unwrap().remove(0);
        let written = text(&read(&format!("SELECT CAST({value} AS {sql_type})")), 0);
        let found = kept(
            &file,
            Engine::Duckdb,
            TypeFamily::Struct,
            sql_type,
            &[&written],
            &[&written],
        );
        assert_eq!(found, sql_type);
        let same = format!(
            "SELECT c IS NOT DISTINCT FROM CAST({value} AS {sql_type}) \
             FROM results.\"t (partial)\" LIMIT 1"
        );
        assert_eq!(text(&read(&same), 0), "true", "{written}");
    }
}

#[test]
fn sends_a_column_back_to_its_texts_rather_than_lose_a_value() {
    use Engine::*;
    use TypeFamily::*;
    let folder = Folder::new("texts");
    let file = folder.open();
    let cases: &[(Engine, TypeFamily, &str, &[&str])] = &[
        (Mysql, Date, "DATE", &["2026-12-26", "0000-00-00"]),
        (Mysql, Time, "TIME(3)", &["10:00:00.500", "838:59:59.000"]),
        (Mysql, Integer, "INT", &["1", "00042"]),
        (
            Mysql,
            Decimal,
            "DECIMAL(65,30)",
            &[
                "1.500000000000000000000000000000",
                "123456789012.500000000000000000000000000000",
            ],
        ),
        (Postgresql, Date, "date", &["2026-12-26", "0044-03-15 BC"]),
        (Postgresql, Boolean, "boolean", &["t", "yes"]),
        (
            Postgresql,
            Decimal,
            "numeric",
            &["12345678901234567890123456789012345678", "0.5"],
        ),
        (Sqlite, Integer, "INTEGER", &["1", "abc"]),
        (Sqlite, Boolean, "BOOLEAN", &["1", "true"]),
        (Sqlite, Binary, "BLOB", &["0xFF", "abc"]),
        (
            Sqlite,
            Datetime,
            "DATETIME",
            &["2026-12-26 10:00:00", "2026-12-26T10:00:00"],
        ),
    ];
    for (engine, family, name, values) in cases {
        let found = kept(&file, *engine, *family, name, values, values);
        assert_eq!(found, "VARCHAR", "{engine:?} {name}");
    }
}

#[test]
fn gives_a_decimal_without_scale_that_of_its_values() {
    let folder = Folder::new("scale");
    let file = folder.open();
    let found = kept(
        &file,
        Engine::Postgresql,
        TypeFamily::Decimal,
        "numeric",
        &["1", "1.5", "0.125"],
        &["1.000", "1.500", "0.125"],
    );
    assert_eq!(found, "DECIMAL(38,3)");
}

#[test]
fn replaces_a_result_only_once_its_run_is_whole() {
    let folder = Folder::new("replace");
    let columns = [column("id", TypeFamily::Integer, "INT")];
    let whole = ResultTable::whole("clients");
    let partial = ResultTable::partial("clients");
    let read = |file: &ResultFile, table: &ResultTable| {
        file.rows(table, Engine::Mysql, &columns, 0, 10).unwrap()
    };
    {
        let file = folder.open();
        let mut writer = file.write("clients", 7, Engine::Mysql, &columns).unwrap();
        writer.write(&cells(&["1"])).unwrap();
        file.replace("clients").unwrap();
        assert_eq!(file.tables().unwrap(), [(7, whole.clone())]);

        let mut writer = file.write("clients", 8, Engine::Mysql, &columns).unwrap();
        writer.write(&cells(&["2"])).unwrap();
        assert_eq!(read(&file, &whole), cells(&["1"]));
        assert_eq!(read(&file, &partial), cells(&["2"]));
    }
    let file = folder.open();
    assert_eq!(
        file.tables().unwrap(),
        [(7, whole.clone()), (8, partial.clone())]
    );
    file.replace("clients").unwrap();
    assert_eq!(file.tables().unwrap(), [(8, whole.clone())]);
    assert_eq!(read(&file, &whole), cells(&["2"]));

    file.rename(&whole, "CLIENTS").unwrap();
    file.rename(&ResultTable::whole("CLIENTS"), "Clients d'été")
        .unwrap();
    assert_eq!(
        file.tables().unwrap(),
        [(8, ResultTable::whole("Clients d'été"))]
    );
    file.discard(&ResultTable::whole("Clients d'été")).unwrap();
    assert!(file.tables().unwrap().is_empty());
}

#[test]
fn names_every_column_of_a_result() {
    let folder = Folder::new("names");
    let file = folder.open();
    let columns: Vec<ResultColumn> = ["id", "ID", "", "id_1", "a \"b\""]
        .iter()
        .map(|name| column(name, TypeFamily::Integer, "INT"))
        .collect();
    file.write("t", 1, Engine::Mysql, &columns).unwrap();
    let names: Vec<String> = file
        .columns(&ResultTable::partial("t"))
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["id", "ID_1", "column_3", "id_1_1", "a \"b\""]);
}

#[test]
fn refuses_a_file_newer_or_foreign_and_keeps_the_version_a_migration_failed_on() {
    let folder = Folder::new("version");
    let path = folder.file();
    let open = |migrations: &[&str]| ResultFile::open(&path, migrations).map(drop);
    open(&[MIGRATION]).unwrap();
    let failing = "CREATE TABLE main.kept (a INTEGER); SELECT * FROM missing;";
    assert!(matches!(
        open(&[MIGRATION, failing]),
        Err(ResultFileError::Engine(_))
    ));
    open(&[MIGRATION, "CREATE TABLE main.kept (a INTEGER);"]).unwrap();
    assert!(matches!(
        open(&[MIGRATION]),
        Err(ResultFileError::Newer { found: 2, known: 1 })
    ));
    let foreign = folder.0.join("foreign.duckdb");
    {
        let environment = instances::environment().unwrap();
        let instance = environment
            .open(duckdb_neo::environment::StorageLocation::OnDisk(
                foreign.to_string_lossy().into_owned(),
            ))
            .unwrap();
        texts(
            &instance.connect().unwrap(),
            "CREATE TABLE t (a INTEGER)",
            &[],
        )
        .unwrap();
    }
    assert!(matches!(
        ResultFile::open(&foreign, &[MIGRATION]).map(drop),
        Err(ResultFileError::Unversioned)
    ));
}

/// Times of the writing and of the reading of a million rows, for
/// `docs/reference/PERFORMANCES.md`.
#[test]
#[ignore = "a measure, to run alone: --ignored --nocapture measures_"]
fn measures_a_million_rows() {
    let folder = Folder::new("measure");
    let file = folder.open();
    let columns = [
        column("id", TypeFamily::Integer, "INT"),
        column("name", TypeFamily::Text, "VARCHAR(50)"),
        column("city", TypeFamily::Text, "VARCHAR(50)"),
        column("amount", TypeFamily::Decimal, "DECIMAL(10,2)"),
        column("at", TypeFamily::Datetime, "DATETIME(6)"),
        column("ratio", TypeFamily::Float, "DOUBLE"),
    ];
    let chunk = |first: usize| -> Vec<Vec<Cell>> {
        (first..first + 10_000)
            .map(|id| {
                vec![
                    Some(id.to_string()),
                    Some(format!("Customer number {id}")),
                    Some(["Paris", "Lyon", "Nantes"][id % 3].to_string()),
                    Some(format!("{}.{:02}", id % 9_000, id % 100)),
                    Some(format!(
                        "2026-12-26 10:{:02}:{:02}.{:06}",
                        id / 60 % 60,
                        id % 60,
                        id
                    )),
                    Some((id as f64 / 7.0).to_string()),
                ]
            })
            .collect()
    };
    let mut writing = std::time::Duration::ZERO;
    let mut writer = file.write("t", 1, Engine::Mysql, &columns).unwrap();
    for first in (0..1_000_000).step_by(10_000) {
        let rows = chunk(first);
        let start = std::time::Instant::now();
        writer.write(&rows).unwrap();
        writing += start.elapsed();
    }
    let start = std::time::Instant::now();
    file.replace("t").unwrap();
    let replacing = start.elapsed();
    let whole = ResultTable::whole("t");
    let start = std::time::Instant::now();
    let read = file
        .rows(&whole, Engine::Mysql, &columns, 900_000, 1_000)
        .unwrap();
    let page = start.elapsed();
    assert_eq!(read, chunk(900_000)[..1_000]);
    let start = std::time::Instant::now();
    let mut count = 0;
    for first in (0..1_000_000).step_by(10_000) {
        count += file
            .rows(&whole, Engine::Mysql, &columns, first, 10_000)
            .unwrap()
            .len();
    }
    assert_eq!(count, 1_000_000);
    println!(
        "write {writing:?}, replace {replacing:?}, 1,000 rows {page:?}, every row {:?}",
        start.elapsed()
    );
    drop((writer, file));
    println!(
        "file {} MB",
        std::fs::metadata(folder.file()).unwrap().len() / 1_000_000
    );
}

/// The section of the files of `docs/reference/DATABASE-SCHEMA.md` tells the
/// tables of Prisme as they are, and each has its comment in the file.
#[test]
fn the_document_of_the_schema_follows_the_file() {
    let folder = Folder::new("document");
    let connection = folder.open().connect().unwrap();
    let real: Vec<String> = texts(
        &connection,
        "SELECT '`' || column_name || '` | `' || data_type || '`' \
         || CASE WHEN is_nullable THEN ' or `NULL`' ELSE '' END, \
         c.comment IS NOT NULL AND t.comment IS NOT NULL \
         FROM duckdb_columns() c JOIN duckdb_tables() t USING (database_name, schema_name, table_name) \
         WHERE schema_name = 'prisme' ORDER BY table_name DESC, column_index",
        &[],
    )
    .unwrap()
    .iter()
    .map(|row| {
        assert_eq!(text(row, 1), "true", "no comment: {}", text(row, 0));
        text(row, 0)
    })
    .collect();
    let document = include_str!("../../../../../docs/reference/DATABASE-SCHEMA.md");
    let (_, section) = document
        .split_once("## Files of the notebooks (DuckDB)")
        .unwrap();
    let documented: Vec<String> = section
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .map(|row| {
            let mut cells = row.split(" | ");
            format!("`{} | {}", cells.next().unwrap(), cells.next().unwrap())
        })
        .collect();
    assert_eq!(documented, real);
}

/// Variable that gives its file to the process the next test kills.
const KILLED_FILE: &str = "PRISME_TEST_KILLED_FILE";

/// Rows of each run of the process killed, several chunks of them.
const KILLED_ROWS: usize = 6_000;

/// Not a test: the process that `keeps_a_whole_result_when_killed` kills. It
/// replaces the result of a cell again and again, each run writing its number
/// in every row, and tells each run once it is in place.
#[test]
#[ignore = "run by keeps_a_whole_result_when_killed"]
fn replaces_until_killed() {
    let Ok(path) = std::env::var(KILLED_FILE) else {
        return;
    };
    let file = ResultFile::open(Path::new(&path), &[MIGRATION]).unwrap();
    let columns = [column("run", TypeFamily::Integer, "BIGINT")];
    let first = file.tables().unwrap().iter().map(|(run, _)| *run).max();
    for run in first.unwrap_or(0) + 1..i64::MAX {
        let mut writer = file.write("clients", run, Engine::Mysql, &columns).unwrap();
        for _ in 0..3 {
            let rows = vec![vec![Some(run.to_string())]; KILLED_ROWS / 3];
            writer.write(&rows).unwrap();
        }
        file.replace("clients").unwrap();
        println!("run {run}");
    }
}

/// A process killed while it fills or replaces a result leaves the last one
/// it told whole, or a later one, with the run it comes from. Each kill waits
/// for a first run, then for a delay that changes: a busy machine slows the
/// test down, without leaving it nothing to check.
#[test]
#[ignore = "about 20 s: --ignored keeps_a_whole"]
fn keeps_a_whole_result_when_killed() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    let run_told = |line: &str| line.trim().rsplit_once("run ")?.1.parse::<i64>().ok();
    let folder = Folder::new("killed");
    let columns = [column("run", TypeFamily::Integer, "BIGINT")];
    let mut told = 0;
    let mut partial = 0;
    for turn in 0..60_u64 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--nocapture", "replaces_until_killed"])
            .env(KILLED_FILE, folder.file())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        told = loop {
            let mut line = String::new();
            let read = stdout.read_line(&mut line).unwrap();
            assert!(read > 0, "the process ended before its first run");
            if let Some(run) = run_told(&line) {
                break run;
            }
        };
        std::thread::sleep(std::time::Duration::from_millis(turn * 37 % 200));
        child.kill().unwrap();
        child.wait().unwrap();
        let mut output = String::new();
        stdout.read_to_string(&mut output).unwrap();
        let last = output
            .split_inclusive('\n')
            .filter(|line| line.ends_with('\n'))
            .filter_map(run_told)
            .next_back();
        told = last.unwrap_or(told);
        let file = folder.open();
        for (run, table) in file.tables().unwrap() {
            if table.partial {
                partial += 1;
                continue;
            }
            assert!(run >= told, "run {told} told, {run} found");
            let rows = file
                .rows(&table, Engine::Mysql, &columns, 0, u64::MAX)
                .unwrap();
            assert_eq!(rows, vec![vec![Some(run.to_string())]; KILLED_ROWS]);
        }
    }
    println!("60 kills, {told} runs, {partial} partial tables left");
}

#[test]
fn looks_up_a_name_among_the_tables_then_the_results() {
    let folder = Folder::new("lookup");
    let file = folder.open();
    let connection = file.connect().unwrap();
    let run = |sql: &str| texts(&connection, sql, &[]).unwrap();
    let first = |sql: &str| run(sql)[0][0].clone().unwrap();
    let (target, _) = file.source(OpenOptions::default());
    run("CREATE TABLE results.a AS SELECT 'result' AS c");
    run("CREATE TABLE results.b AS SELECT 'result' AS c");
    run("CREATE TABLE main.b AS SELECT 'table' AS c");
    run(&target.init_statements[0]);
    run("CREATE TABLE d AS SELECT 1 AS n");
    assert_eq!(first("SELECT c FROM a"), "result");
    assert_eq!(first("SELECT c FROM b"), "table");
    let schema = first("SELECT schema_name FROM duckdb_tables() WHERE table_name = 'd'");
    assert_eq!(schema, "main");
}
