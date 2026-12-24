//! Measures of ClickHouse for its connector (`docs/roadmaps/CLICKHOUSE.md`,
//! step 0), on the containers of the version research
//! `prisme-probe-clickhouse-<version>`, started first. A first argument runs
//! one measure only (`MEASURES`, `all` for every one), a second one measures
//! one server only (`SERVERS`), so that the servers can be measured side by
//! side. The results are recorded in
//! `docs/reference/SQL-COMPARISON.md`.

mod catalog;
mod dialect;
mod http;
mod native;

use std::time::{Duration, Instant};

use http::{Answer, Http};
use native::{Native, Packet};

/// Servers measured: version, port of the HTTP interface.
const SERVERS: [(&str, u16); 5] = [
    ("25.3.14.14", 12503),
    ("25.8.33.6", 12508),
    ("26.3.83.10", 12603),
    ("26.8.72.6", 12608),
    ("26.12.4.14", 12612),
];

/// Names of the measures.
const MEASURES: [&str; 12] = [
    "protocols",
    "identity",
    "values",
    "sessions",
    "errors",
    "cancellation",
    "read-only",
    "writes",
    "progress",
    "corpus",
    "catalog",
    "connections",
];

/// Format of the results asked to the server.
const TSV: (&str, &str) = ("default_format", "TabSeparatedWithNamesAndTypes");

/// Binary format compared with it.
const ROW_BINARY: (&str, &str) = ("default_format", "RowBinary");

/// Expressions whose text and type are measured.
const VALUES: [&str; 44] = [
    "true",
    "toUInt64(18446744073709551615)",
    "toInt256('-57896044618658097711785492504343953926634992332820282019728792003956564819968')",
    "toUInt256('115792089237316195423570985008687907853269984665640564039457584007913129639935')",
    "toFloat64(1e300)",
    "toFloat32(0.1)",
    "toFloat64(1e-7)",
    "1/0",
    "-1/0",
    "0/0",
    "toDecimal64(12.5, 4)",
    "toDecimal256('1234567890.1234567890', 10)",
    "'a\\tb\\nc\\\\d'",
    "'\\\\N'",
    "''",
    "'NULL'",
    "unhex('00ff80')",
    "toFixedString('ab', 4)",
    "toDate('2026-12-22')",
    "toDate32('1900-01-01')",
    "toDateTime('2026-12-22 14:45:30', 'Europe/Paris')",
    "toDateTime64('2026-12-22 14:45:30.123456', 6, 'UTC')",
    "INTERVAL 3 DAY",
    "toUUID('61f0c404-5cb3-11e7-907b-a6006ad3dba0')",
    "toIPv4('10.0.0.1')",
    "toIPv6('2001:db8::1')",
    "CAST('a', 'Enum8(\\'a\\' = 1, \\'b\\' = 2)')",
    "toLowCardinality('x')",
    "toLowCardinality(toNullable('x'))",
    "CAST(NULL, 'Nullable(Int32)')",
    "NULL",
    "[1, NULL, 3]",
    "['a\\tb', 'it\\'s', '']",
    "[]",
    "(1, 'a', NULL)",
    "CAST((1, 'a'), 'Tuple(id UInt8, name String)')",
    "map('k', 1, 'l', 2)",
    "[(1, 'a'), (2, 'b')]::Nested(id UInt8, name String)",
    "CAST(42, 'Variant(String, UInt64)')",
    "CAST(42, 'Dynamic')",
    "CAST('{\"a\": {\"b\": 1}, \"c\": [1, 2]}', 'JSON')",
    "(1.5, 2.5)::Point",
    "sumState(1)",
    "now() - now()",
];

/// Prints a title.
fn title(text: &str) {
    println!("\n## {text}");
}

/// Prints an answer: status, headers `names`, body and failure.
fn show(label: &str, answer: &Answer, names: &[&str]) {
    let headers: Vec<String> = names
        .iter()
        .filter_map(|name| Some(format!("{name}={}", answer.header(name)?)))
        .collect();
    println!(
        "- {label}: {} [{}] {}{}",
        answer.status,
        headers.join(", "),
        answer.text(420),
        answer
            .broken
            .as_ref()
            .map(|error| format!(" BROKEN {}", error.chars().take(200).collect::<String>()))
            .unwrap_or_default(),
    );
}

/// Identity of the server and defaults of the settings the connector reads.
async fn identity(http: &Http) {
    let sql = "SELECT version(), timezone(), currentUser(), currentDatabase(), \
               (SELECT groupArray((name, value)) FROM system.settings WHERE name IN \
               ('readonly', 'mutations_sync', 'max_execution_time', 'http_response_buffer_size', \
               'wait_end_of_query', 'join_use_nulls', 'lightweight_deletes_sync', \
               'cancel_http_readonly_queries_on_client_close', 'http_write_exception_in_output_format', \
               'output_format_decimal_trailing_zeros', 'date_time_output_format'))";
    show(
        "identity",
        &http.run(sql, &[]).await,
        &["timezone", "server-display-name"],
    );
}

/// Text and type of each value of `VALUES`, read in `TabSeparated`.
async fn values(http: &Http) {
    for expression in VALUES {
        let answer = http.run(&format!("SELECT {expression} AS v"), &[TSV]).await;
        let text = answer.text(230);
        println!(
            "- {expression} → {}",
            text.strip_prefix("v⏎").unwrap_or(&text)
        );
    }
}

/// Sessions: temporary tables, settings, current database, expiry, two
/// statements at once.
async fn sessions(http: &Http) {
    let session = ("session_id", "prisme-measure");
    let short = ("session_timeout", "2");
    show("USE", &http.run("USE system", &[session]).await, &[]);
    show(
        "database after USE",
        &http.run("SELECT currentDatabase()", &[session]).await,
        &[],
    );
    show(
        "database by parameter",
        &http
            .run(
                "SELECT currentDatabase()",
                &[session, ("database", "default")],
            )
            .await,
        &[],
    );
    show(
        "database after the parameter",
        &http.run("SELECT currentDatabase()", &[session]).await,
        &[],
    );
    show(
        "SET",
        &http.run("SET max_threads = 3", &[session]).await,
        &[],
    );
    show(
        "setting read",
        &http
            .run("SELECT getSetting('max_threads')", &[session])
            .await,
        &[],
    );
    show(
        "temporary table",
        &http
            .run("CREATE TEMPORARY TABLE t (a UInt8)", &[session])
            .await,
        &[],
    );
    show(
        "its rows",
        &http
            .run("SELECT count() FROM t", &[session, ("session_check", "1")])
            .await,
        &[],
    );
    show(
        "without the session",
        &http.run("SELECT count() FROM t", &[]).await,
        &["exception-code"],
    );
    show(
        "temporary table without session",
        &http.run("CREATE TEMPORARY TABLE t (a UInt8)", &[]).await,
        &["exception-code"],
    );
    let alone = [session];
    let long = http.run("SELECT sleep(1)", &alone);
    let second = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        http.run("SELECT 1", &[session]).await
    };
    let (_, second) = tokio::join!(long, second);
    show("two at once", &second, &["exception-code"]);
    show(
        "short session",
        &http
            .run(
                "SET max_threads = 3",
                &[("session_id", "prisme-short"), short],
            )
            .await,
        &[],
    );
    tokio::time::sleep(Duration::from_secs(5)).await;
    show(
        "expired, checked",
        &http
            .run(
                "SELECT 1",
                &[("session_id", "prisme-short"), ("session_check", "1")],
            )
            .await,
        &["exception-code"],
    );
    show(
        "timeout above the maximum",
        &http
            .run(
                "SELECT 1",
                &[("session_id", "prisme-long"), ("session_timeout", "999999")],
            )
            .await,
        &["exception-code"],
    );
}

/// Errors: before the first rows, after them, and the statements refused.
async fn errors(http: &Http) {
    for sql in [
        "SELEC 1",
        "SELECT\n  1 +* 2",
        "SELECT * FROM missing",
        "SELECT unknown_column",
        "SELECT toUInt8('x')",
        "SELECT 1; SELECT 2",
        "SELECT 1;",
        "SELECT 1 -- end",
    ] {
        show(
            &sql.replace('\n', "⏎"),
            &http.run(sql, &[TSV]).await,
            &["exception-code"],
        );
    }
    let late = "SELECT throwIf(number = 3000000) FROM numbers(10000000)";
    let answer = http.run(late, &[TSV, ("max_block_size", "1000")]).await;
    let tail: Vec<u8> = answer.body.iter().rev().take(420).rev().copied().collect();
    println!(
        "- after the first rows: {} tag={:?} code={:?} bytes={} broken={:?}\n  end: {:?}",
        answer.status,
        answer.header("exception-tag"),
        answer.header("exception-code"),
        answer.body.len(),
        answer.broken,
        String::from_utf8_lossy(&tail)
    );
}

/// Cancellation: by `KILL QUERY`, and by closing the connection.
async fn cancellation(http: &Http) {
    let endless = "SELECT count() FROM numbers(1000000000000) WHERE NOT ignore(sipHash64(number))";
    let id = ("query_id", "prisme-kill");
    let start = Instant::now();
    let running = async {
        let answer = http.run(endless, &[TSV, id]).await;
        (answer, start.elapsed())
    };
    let kill = async {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let answer = http
            .run("KILL QUERY WHERE query_id = 'prisme-kill' ASYNC", &[])
            .await;
        (answer, start.elapsed())
    };
    let ((stopped, end), (killed, sent)) = tokio::join!(running, kill);
    show("KILL QUERY", &killed, &[]);
    show("statement stopped", &stopped, &["exception-code"]);
    println!(
        "  stopped {} ms after the answer of KILL",
        end.saturating_sub(sent).as_millis()
    );

    for (label, extra, mode) in [("0", "0", "0"), ("1", "1", "0"), ("1-ro", "1", "2")] {
        let name = format!("prisme-close-{label}");
        let parameters = [
            TSV,
            ("query_id", name.as_str()),
            ("cancel_http_readonly_queries_on_client_close", extra),
            ("readonly", mode),
        ];
        let _ = tokio::time::timeout(Duration::from_secs(1), http.run(endless, &parameters)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let left = http
            .run(
                &format!("SELECT count() FROM system.processes WHERE query_id = '{name}'"),
                &[],
            )
            .await;
        println!(
            "- connection closed, cancel_http_readonly_queries_on_client_close={extra}, readonly={mode}: still running {}",
            left.text(20)
        );
        http.run(&format!("KILL QUERY WHERE query_id = '{name}' SYNC"), &[])
            .await;
    }
}

/// Read-only: `readonly=2`, what lifts it, and an account in `readonly=1`.
async fn read_only(http: &Http, url: &str) {
    let mode = ("readonly", "2");
    http.run(
        "CREATE TABLE IF NOT EXISTS default.ro (a UInt8) ENGINE = MergeTree ORDER BY a",
        &[],
    )
    .await;
    for sql in [
        "INSERT INTO default.ro VALUES (1)",
        "CREATE TABLE default.ro2 (a UInt8) ENGINE = Memory",
        "SELECT 1 SETTINGS readonly = 0",
        "SET readonly = 0",
        "SELECT 1 SETTINGS max_threads = 2",
        "CREATE TEMPORARY TABLE tt (a UInt8)",
        "KILL QUERY WHERE query_id = 'x'",
        "SYSTEM FLUSH LOGS",
        "INSERT INTO FUNCTION file('x.csv', 'CSV', 'a UInt8') VALUES (1)",
    ] {
        show(
            sql,
            &http.run(sql, &[mode, ("session_id", "prisme-ro")]).await,
            &["exception-code"],
        );
    }
    show(
        "DROP USER",
        &http.run("DROP USER IF EXISTS measures_ro", &[]).await,
        &[],
    );
    show(
        "CREATE USER",
        &http
            .run(
                "CREATE USER measures_ro IDENTIFIED BY 'ro' SETTINGS readonly = 1",
                &[],
            )
            .await,
        &[],
    );
    http.run("GRANT SELECT ON *.* TO measures_ro", &[]).await;
    let account = Http::new(url, "measures_ro", "ro");
    show(
        "readonly=1, plain",
        &account.run("SELECT 1", &[]).await,
        &["exception-code"],
    );
    for parameter in [
        TSV,
        ("query_id", "ro-1"),
        ("session_id", "ro-session"),
        ("database", "system"),
        mode,
        ("max_threads", "2"),
        ("send_progress_in_http_headers", "1"),
        ("wait_end_of_query", "1"),
    ] {
        show(
            &format!("readonly=1, {}={}", parameter.0, parameter.1),
            &account.run("SELECT 1", &[parameter]).await,
            &["exception-code"],
        );
    }
    show(
        "wrong password",
        &Http::new(url, "measures_ro", "x")
            .run("SELECT 1", &[])
            .await,
        &["exception-code"],
    );
    show(
        "readonly read",
        &account.run("SELECT getSetting('readonly')", &[]).await,
        &[],
    );
}

/// Outcome of the writes, and mutations.
async fn writes(http: &Http) {
    let end = ("wait_end_of_query", "1");
    for sql in [
        "DROP TABLE IF EXISTS default.w",
        "CREATE TABLE default.w (a UInt64, b String) ENGINE = MergeTree ORDER BY a",
        "INSERT INTO default.w SELECT number, 'x' FROM numbers(1000)",
        "INSERT INTO default.w VALUES (5000, 'v'), (5001, 'v')",
        "ALTER TABLE default.w UPDATE b = 'y' WHERE a < 10",
        "ALTER TABLE default.w DELETE WHERE a >= 990 AND a < 1000",
        "DELETE FROM default.w WHERE a = 5000",
        "UPDATE default.w SET b = 'z' WHERE a = 1",
        "OPTIMIZE TABLE default.w FINAL",
        "TRUNCATE TABLE default.w",
    ] {
        show(
            sql,
            &http.run(sql, &[end]).await,
            &["exception-code", "summary"],
        );
    }
    http.run(
        "INSERT INTO default.w SELECT number, 'x' FROM numbers(1000)",
        &[],
    )
    .await;
    http.run(
        "ALTER TABLE default.w UPDATE b = toString(sleepEachRow(0.002)) WHERE 1",
        &[],
    )
    .await;
    let pending = "SELECT mutation_id, command, is_done, parts_to_do, latest_fail_reason FROM system.mutations WHERE table = 'w' ORDER BY toUInt32OrZero(extract(mutation_id, '[0-9]+')) DESC LIMIT 1";
    show("mutation just started", &http.run(pending, &[]).await, &[]);
    let failing = "ALTER TABLE default.w UPDATE b = toString(toUInt8(concat('x', b))) WHERE 1";
    show(
        "mutation to fail",
        &http.run(failing, &[]).await,
        &["exception-code"],
    );
    tokio::time::sleep(Duration::from_secs(4)).await;
    show("mutation that fails", &http.run(pending, &[]).await, &[]);
    http.run("DROP TABLE default.w", &[]).await;
}

/// Progress: the headers, and `system.processes`.
async fn progress(http: &Http) {
    let slow = "SELECT sum(sipHash64(number)) FROM numbers(60000000)";
    let parameters = [
        ("query_id", "prisme-progress"),
        ("send_progress_in_http_headers", "1"),
        ("http_headers_progress_interval_ms", "500"),
    ];
    let running = http.run(slow, &parameters);
    let reading = async {
        for _ in 0..3 {
            tokio::time::sleep(Duration::from_millis(400)).await;
            let sql = "SELECT elapsed, read_rows, read_bytes, total_rows_approx, memory_usage FROM system.processes WHERE query_id = 'prisme-progress'";
            show("system.processes", &http.run(sql, &[]).await, &[]);
        }
    };
    let (answer, ()) = tokio::join!(running, reading);
    let headers: Vec<_> = answer
        .headers
        .iter()
        .filter(|(name, _)| name == "progress")
        .collect();
    println!(
        "- headers of progress: {}, first {:?}",
        headers.len(),
        headers.first()
    );
    show("result", &answer, &["summary"]);
}

/// Cells of a result in `TabSeparated`, unescaped, read as they arrive:
/// their number, and the bytes of their text.
async fn read_tsv(http: &Http, sql: &str, compressed: bool) -> (usize, usize) {
    let mut parameters = vec![TSV];
    if compressed {
        parameters.push(("enable_http_compression", "1"));
    }
    let mut response = http.send(sql, &parameters).await.expect("an answer");
    let (mut cells, mut bytes) = (0, 0);
    let mut cell: Vec<u8> = Vec::new();
    let mut escaped = false;
    while let Some(chunk) = response.chunk().await.expect("a chunk") {
        for byte in chunk {
            match byte {
                _ if escaped => {
                    escaped = false;
                    cell.push(byte);
                }
                b'\\' => escaped = true,
                b'\t' | b'\n' => {
                    let text = String::from_utf8_lossy(&cell).into_owned();
                    cells += 1;
                    bytes += text.len();
                    std::hint::black_box(text);
                    cell.clear();
                }
                _ => cell.push(byte),
            }
        }
    }
    (cells, bytes)
}

/// Bytes of the answer to `sql` in `format`, read as they arrive without being
/// decoded: the time of the server and of the transfer. No cell is counted.
async fn transfer(http: &Http, sql: &str, format: (&str, &str)) -> (usize, usize) {
    let mut response = http.send(sql, &[format]).await.expect("an answer");
    let mut bytes = 0;
    while let Some(chunk) = response.chunk().await.expect("a chunk") {
        bytes += chunk.len();
    }
    (0, bytes)
}

/// Cells of `sql` through the native protocol: their number, and the bytes of
/// their text.
async fn read_native(native: &mut Native, sql: &str) -> (usize, usize) {
    native.query(sql, &[]).await.expect("a statement");
    let (mut cells, mut bytes) = (0, 0);
    loop {
        match native.packet().await.expect("a packet") {
            Packet::Data(_, columns) => {
                cells += columns.iter().map(Vec::len).sum::<usize>();
                let texts = columns.iter().flatten().flatten();
                bytes += texts.map(String::len).sum::<usize>();
            }
            Packet::Exception(code, name, message) => panic!("{code} {name} {message}"),
            Packet::End => return (cells, bytes),
            Packet::Progress(..) | Packet::Other(_) => {}
        }
    }
}

/// Cells of the large result of `protocols` in `RowBinary`, decoded with its
/// types known beforehand: their number, and the bytes of their text.
async fn read_row_binary(http: &Http, sql: &str) -> (usize, usize) {
    let answer = http.run(sql, &[ROW_BINARY]).await;
    let body = &answer.body;
    let (mut at, mut cells, mut bytes) = (0, 0, 0);
    let mut take = |text: String| {
        cells += 1;
        bytes += text.len();
        std::hint::black_box(text);
    };
    let number = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().expect("8 bytes"));
    while at < body.len() {
        take(number(at).to_string());
        take(f64::from_bits(number(at + 8)).to_string());
        // The texts of this result are shorter than 128 bytes.
        let length = usize::from(body[at + 16]);
        at += 17;
        take(String::from_utf8_lossy(&body[at..at + length]).into_owned());
        at += length;
        let seconds = u32::from_le_bytes(body[at..at + 4].try_into().expect("4 bytes"));
        take(native::date_time(u64::from(seconds)));
        at += 5;
        if body[at - 1] == 0 {
            take(number(at).to_string());
            at += 8;
        } else {
            take(String::new());
        }
    }
    (cells, bytes)
}

/// TLS, by mode, and the ways an account authenticates.
async fn connections(http: &Http, port: u16) {
    let authority = std::fs::read("target/clickhouse-measures/tls/ca.pem")
        .expect("the authority of bench/clickhouse/servers.sh");
    let authority = reqwest::Certificate::from_pem(&authority).expect("a certificate");
    let clear = format!("http://127.0.0.1:{port}");
    let secure = port + 20000;
    let builder = reqwest::Client::builder;
    let known = || builder().tls_certs_only([authority.clone()]);
    let cases = [
        ("known authorities", builder(), "localhost"),
        (
            "require",
            builder().tls_danger_accept_invalid_certs(true),
            "127.0.0.1",
        ),
        (
            "verify-ca, other name",
            known().tls_danger_accept_invalid_hostnames(true),
            "127.0.0.1",
        ),
        ("verify-full", known(), "localhost"),
        ("verify-full, other name", known(), "127.0.0.1"),
    ];
    for (label, builder, host) in cases {
        let client = builder.build().expect("a client");
        let answer = http
            .through(client, &format!("https://{host}:{secure}"))
            .run("SELECT 1", &[])
            .await;
        println!(
            "- TLS, {label}: {} {} {}",
            answer.status,
            answer.text(80),
            cause(&answer)
        );
    }
    let client = reqwest::Client::new();
    let answer = http
        .through(client.clone(), &format!("http://127.0.0.1:{secure}"))
        .run("SELECT 1", &[])
        .await;
    println!(
        "- in clear on the port of TLS: {} {} {}",
        answer.status,
        answer.text(80),
        cause(&answer)
    );
    let answer = http
        .through(client.clone(), &format!("https://127.0.0.1:{port}"))
        .run("SELECT 1", &[])
        .await;
    println!(
        "- TLS on the port in clear: {} {} {}",
        answer.status,
        answer.text(80),
        cause(&answer)
    );
    let answer = http
        .through(client, &format!("http://127.0.0.1:{}", port + 10000))
        .run("SELECT 1", &[])
        .await;
    println!(
        "- HTTP on the native port: {} {} {}",
        answer.status,
        answer.text(160),
        cause(&answer)
    );

    for (name, method) in [
        ("sha256", "IDENTIFIED WITH sha256_password BY 'p'"),
        ("double_sha1", "IDENTIFIED WITH double_sha1_password BY 'p'"),
        ("bcrypt", "IDENTIFIED WITH bcrypt_password BY 'p'"),
        ("scram", "IDENTIFIED WITH scram_sha256_password BY 'p'"),
        ("nothing", "IDENTIFIED WITH no_password"),
        ("host", "IDENTIFIED BY 'p' HOST IP '10.9.9.9'"),
        ("expired", "IDENTIFIED BY 'p' VALID UNTIL '2020-01-01'"),
    ] {
        let account = format!("measures_{name}");
        http.run(&format!("DROP USER IF EXISTS {account}"), &[])
            .await;
        show(
            &format!("create {name}"),
            &http
                .run(&format!("CREATE USER {account} {method}"), &[])
                .await,
            &["exception-code"],
        );
        show(
            &format!("account {name}"),
            &Http::new(&clear, &account, "p")
                .run("SELECT currentUser()", &[])
                .await,
            &["exception-code"],
        );
        http.run(&format!("DROP USER IF EXISTS {account}"), &[])
            .await;
    }
    show(
        "database unknown",
        &http.run("SELECT 1", &[("database", "missing")]).await,
        &["exception-code"],
    );
}

/// Innermost causes of a failure of `reqwest`.
fn cause(answer: &Answer) -> String {
    let text = answer.broken.clone().unwrap_or_default();
    let start = text.find("source:").unwrap_or(0);
    text[start..].chars().take(330).collect()
}

/// The two protocols: times of a small statement and of a large result,
/// types without a decoder, error and cancellation of the native one.
async fn protocols(http: &Http, port: u16) {
    let address = format!("127.0.0.1:{port}");
    let mut native = match Native::open(&address, "default", "probe").await {
        Ok(native) => native,
        Err(error) => return println!("- native: {error}"),
    };
    println!("- native: {}", native.server);
    const TIMES: u32 = 200;
    let start = Instant::now();
    for _ in 0..TIMES {
        http.run("SELECT 1", &[TSV]).await;
    }
    println!("- SELECT 1, http: {:?}", start.elapsed() / TIMES);
    let start = Instant::now();
    for _ in 0..TIMES {
        native.query("SELECT 1", &[]).await.expect("a statement");
        while !matches!(native.packet().await.expect("a packet"), Packet::End) {}
    }
    println!("- SELECT 1, native: {:?}", start.elapsed() / TIMES);

    let large = "SELECT number, number / 7 AS f, toString(number) AS s, \
                 toDateTime(number, 'UTC')::DateTime AS d, if(number % 3 = 0, NULL, number) AS n \
                 FROM numbers(1000000)";
    // One round to warm up, then the rounds measured; the first way of a round
    // changes from one to the next, so that none always runs first.
    const ROUNDS: usize = 7;
    const WAYS: [&str; 5] = [
        "HTTP text, transfer alone",
        "HTTP text",
        "HTTP RowBinary, transfer alone",
        "HTTP RowBinary",
        "native",
    ];
    let mut times = [const { Vec::new() }; WAYS.len()];
    for round in 0..=ROUNDS {
        for turn in 0..WAYS.len() {
            let way = (round + turn) % WAYS.len();
            let start = Instant::now();
            let (cells, bytes) = match way {
                0 => transfer(http, large, TSV).await,
                1 => read_tsv(http, large, false).await,
                2 => transfer(http, large, ROW_BINARY).await,
                3 => read_row_binary(http, large).await,
                _ => read_native(&mut native, large).await,
            };
            if round == 0 {
                println!("- {}: {cells} cells, {bytes} bytes", WAYS[way]);
            } else {
                times[way].push(start.elapsed());
            }
        }
    }
    for (way, mut times) in WAYS.iter().zip(times) {
        times.sort();
        println!(
            "- 1 M rows, {way}: median {:.2?}, {:.2?} to {:.2?}, {ROUNDS} rounds",
            times[ROUNDS / 2],
            times[0],
            times[ROUNDS - 1]
        );
    }

    native
        .query(
            "SELECT throwIf(number = 100000) FROM numbers(1000000)",
            &[("max_block_size", "1000")],
        )
        .await
        .expect("a statement");
    let mut rows = 0;
    loop {
        match native.packet().await.expect("a packet") {
            Packet::Data(_, columns) => rows += columns.first().map_or(0, Vec::len),
            Packet::Exception(code, name, message) => {
                break println!(
                    "- error after {rows} rows, native: {code} {name} {}",
                    message.chars().take(120).collect::<String>()
                );
            }
            Packet::End => break println!("- no error, native"),
            _ => {}
        }
    }
    native
        .query(
            "SELECT count() FROM numbers(1000000000000) WHERE NOT ignore(sipHash64(number))",
            &[],
        )
        .await
        .expect("a statement");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let start = Instant::now();
    native.cancel().await.expect("a cancellation");
    let end = loop {
        match native.packet().await {
            Ok(Packet::End) => break "end of stream".to_string(),
            Ok(Packet::Exception(code, name, _)) => break format!("{code} {name}"),
            Err(error) => break error.to_string(),
            _ => {}
        }
    };
    println!("- cancelled, native: {end} after {:?}", start.elapsed());
}

#[tokio::main]
async fn main() {
    let asked = std::env::args().nth(1).filter(|name| name != "all");
    let server = std::env::args().nth(2);
    if let Some(name) = &asked
        && !MEASURES.contains(&name.as_str())
    {
        eprintln!("unknown measure {name}, one of {MEASURES:?}");
        std::process::exit(2);
    }
    for name in MEASURES {
        if asked.as_ref().is_some_and(|asked| asked != name) {
            continue;
        }
        for (version, port) in SERVERS {
            if server.as_ref().is_some_and(|server| server != version) {
                continue;
            }
            title(&format!("{name}, {version}"));
            let url = format!("http://127.0.0.1:{port}");
            let http = Http::new(&url, "default", "probe");
            match name {
                "protocols" => protocols(&http, port + 10000).await,
                "identity" => identity(&http).await,
                "values" => values(&http).await,
                "sessions" => sessions(&http).await,
                "errors" => errors(&http).await,
                "cancellation" => cancellation(&http).await,
                "read-only" => read_only(&http, &url).await,
                "writes" => writes(&http).await,
                "corpus" => dialect::corpus(&http).await,
                "connections" => connections(&http, port).await,
                "catalog" => catalog::catalog(&http).await,
                _ => progress(&http).await,
            }
        }
    }
}
