//! Measures of the dialect of PostgreSQL against the `PostgreSqlDialect` of
//! `sqlparser`, at the version of Prisme (`docs/roadmaps/POSTGRESQL.md`,
//! decision 20): a corpus of statements, each read by `sqlparser` (the kind
//! of statement, and whether its text, printed again, reads the same) and
//! run on every server (accepted, or the SQLSTATE code of its refusal);
//! then the keywords of `pg_get_keywords()`, version by version, and the
//! places of a query where `sqlparser` and the server disagree on them.

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use tokio_postgres::Client;

use crate::{SERVERS, cell, connect};

/// Objects the statements of the corpus use, created again in the schema
/// `corpus` before the corpus runs on a server, and dropped after it.
const FIXTURE: &str = "
DROP SCHEMA IF EXISTS corpus CASCADE;
DROP FOREIGN DATA WRAPPER IF EXISTS corpus_w CASCADE;
CREATE SCHEMA corpus;
SET search_path = corpus, public;
CREATE TABLE t (id int PRIMARY KEY, a int, b text, j jsonb, r int4range, arr int[]);
CREATE TABLE u (id int, t_id int);
CREATE TYPE mood AS ENUM ('a', 'b');
CREATE SEQUENCE s;
CREATE MATERIALIZED VIEW mv AS SELECT id FROM t;
CREATE UNIQUE INDEX ON mv (id);
CREATE TABLE p (id int, at date) PARTITION BY RANGE (at);
CREATE TABLE p1 PARTITION OF p FOR VALUES FROM ('2026-01-01') TO ('2027-01-01');
CREATE PROCEDURE pr0() LANGUAGE plpgsql AS $$ BEGIN NULL; END $$;
CREATE FUNCTION ftr() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE FUNCTION fevt() RETURNS event_trigger LANGUAGE plpgsql AS $$ BEGIN END $$;
CREATE FOREIGN DATA WRAPPER corpus_w;
CREATE SERVER corpus_sv FOREIGN DATA WRAPPER corpus_w;
";

/// Drops the objects of `FIXTURE`.
const CLEANUP: &str = "
DROP SCHEMA IF EXISTS corpus CASCADE;
DROP FOREIGN DATA WRAPPER IF EXISTS corpus_w CASCADE;
DROP ROLE IF EXISTS corpus_role;
";

/// How a statement of the corpus runs on the servers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    /// In a transaction rolled back after it.
    Rolled,
    /// Outside a transaction, the statement refusing to run in one; it
    /// changes only the objects of the corpus.
    Alone,
    /// Not run: it would change the server beyond the corpus
    /// (`ALTER SYSTEM`, `CREATE DATABASE`) or wait for data (`COPY` of
    /// `STDIN` / `STDOUT`).
    Never,
}

use Run::{Alone, Never, Rolled};

/// The corpus: statements of PostgreSQL that Prisme must read, from the
/// syntax of its documentation, each with how it runs.
const CORPUS: &[(&str, Run)] = &[
    // Queries.
    ("SELECT DISTINCT ON (a) a, b FROM t ORDER BY a, b", Rolled),
    ("SELECT * FROM t LIMIT ALL", Rolled),
    (
        "SELECT * FROM t OFFSET 1 ROWS FETCH FIRST 2 ROWS ONLY",
        Rolled,
    ),
    (
        "SELECT * FROM t ORDER BY a FETCH FIRST 2 ROWS WITH TIES",
        Rolled,
    ),
    ("TABLE t", Rolled),
    ("VALUES (1, 'a'), (2, 'b')", Rolled),
    ("SELECT a::text, CAST(b AS int) FROM t", Rolled),
    ("SELECT $$dollar$$, $tag$a$b$tag$", Rolled),
    ("SELECT E'a\\nb', U&'d\\0061t\\+000061'", Rolled),
    ("SELECT B'101', X'1F'", Rolled),
    ("SELECT /* outer /* nested */ comment */ 1", Rolled),
    ("SELECT arr[1], arr[1:2], arr[:1] FROM t", Rolled),
    (
        "SELECT ARRAY[1, 2] || 3, ARRAY(SELECT 1), '{1,2}'::int[]",
        Rolled,
    ),
    (
        "SELECT j -> 'k', j ->> 'k', j #> '{a,b}', j #>> '{a}', j - 'k' FROM t",
        Rolled,
    ),
    (
        "SELECT j @> '{}', j <@ '{}', j ? 'k', j ?| array['a'], j ?& array['a'] FROM t",
        Rolled,
    ),
    ("SELECT j @? '$.a', j @@ '$.a == 1' FROM t", Rolled),
    (
        "SELECT r && int4range(1, 5), r @> 3, r -|- r, lower(r) FROM t",
        Rolled,
    ),
    (
        "SELECT b ~ 'x', b ~* 'x', b !~ 'x', b !~* 'x', b ILIKE 'x%', b SIMILAR TO 'x' FROM t",
        Rolled,
    ),
    (
        "SELECT b ^@ 'x', 2 ^ 3, |/ 16.0, @ -1, 5 % 2, 1 << 2 FROM t",
        Rolled,
    ),
    (
        "SELECT a IS DISTINCT FROM 1, a IS NOT DISTINCT FROM NULL FROM t",
        Rolled,
    ),
    ("SELECT count(*) FILTER (WHERE a > 1) FROM t", Rolled),
    (
        "SELECT string_agg(b, ',' ORDER BY b), array_agg(DISTINCT a) FROM t",
        Rolled,
    ),
    (
        "SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY a) FROM t",
        Rolled,
    ),
    (
        "SELECT a, rank() OVER w FROM t WINDOW w AS (ORDER BY a)",
        Rolled,
    ),
    (
        "SELECT a, sum(a) OVER (ORDER BY a GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW EXCLUDE TIES) FROM t",
        Rolled,
    ),
    (
        "SELECT * FROM t, LATERAL (SELECT * FROM u WHERE u.t_id = t.id) AS l",
        Rolled,
    ),
    (
        "SELECT * FROM generate_series(1, 3) WITH ORDINALITY AS g(v, n)",
        Rolled,
    ),
    (
        "SELECT * FROM ROWS FROM (generate_series(1, 2), generate_series(1, 3))",
        Rolled,
    ),
    (
        "SELECT * FROM t TABLESAMPLE SYSTEM (10) REPEATABLE (1)",
        Rolled,
    ),
    ("SELECT * FROM ONLY t", Rolled),
    (
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) SELECT * FROM r",
        Rolled,
    ),
    ("WITH m AS MATERIALIZED (SELECT 1) SELECT * FROM m", Rolled),
    (
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) SEARCH DEPTH FIRST BY n SET o SELECT * FROM r",
        Rolled,
    ),
    (
        "WITH w AS (DELETE FROM t RETURNING *) SELECT * FROM w",
        Rolled,
    ),
    ("SELECT a FROM t GROUP BY GROUPING SETS ((a), ())", Rolled),
    ("SELECT a FROM t GROUP BY ROLLUP (a), CUBE (a)", Rolled),
    ("SELECT a FROM t GROUP BY DISTINCT ROLLUP (a)", Rolled),
    ("SELECT * FROM t FOR UPDATE SKIP LOCKED", Rolled),
    ("SELECT * FROM t FOR NO KEY UPDATE OF t NOWAIT", Rolled),
    ("SELECT * FROM t WHERE (a, b) = (1, 'x')", Rolled),
    (
        "SELECT ROW(1, 'a'), (t.*)::text, (ROW(1, 2)).f1 FROM t",
        Rolled,
    ),
    (
        "SELECT a FROM t WHERE a = ANY (ARRAY[1, 2]) AND a <> ALL ('{3}')",
        Rolled,
    ),
    (
        "SELECT INTERVAL '1 day' * 2, now() AT TIME ZONE 'UTC', DATE '2026-01-01' + 1",
        Rolled,
    ),
    (
        "SELECT EXTRACT(EPOCH FROM now()), date_trunc('month', now()), now() AT LOCAL",
        Rolled,
    ),
    ("SELECT 'a' COLLATE \"C\" < 'b'", Rolled),
    ("SELECT 1 OPERATOR(pg_catalog.+) 2", Rolled),
    (
        "SELECT JSON_OBJECT('a' : 1), JSON_ARRAY(1, 2), '{}' IS JSON OBJECT",
        Rolled,
    ),
    (
        "SELECT * FROM JSON_TABLE('[1, 2]'::jsonb, '$[*]' COLUMNS (v int PATH '$'))",
        Rolled,
    ),
    (
        "SELECT JSON_VALUE('{\"a\": 1}'::jsonb, '$.a'), JSON_EXISTS('{}'::jsonb, '$.a')",
        Rolled,
    ),
    ("SELECT any_value(a) FROM t", Rolled),
    ("SELECT 1_000_000, 0x1F, 0o17, 0b101", Rolled),
    ("SELECT xmlelement(name a, 'x')", Rolled),
    ("SELECT nextval('s'), currval('s'), setval('s', 5)", Rolled),
    ("SELECT set_config('search_path', 'corpus', false)", Rolled),
    // Writes.
    (
        "INSERT INTO t (id, a) VALUES (1, 2) ON CONFLICT (id) DO UPDATE SET a = EXCLUDED.a RETURNING *",
        Rolled,
    ),
    (
        "INSERT INTO t (id) VALUES (1) ON CONFLICT ON CONSTRAINT t_pkey DO NOTHING",
        Rolled,
    ),
    ("INSERT INTO u DEFAULT VALUES", Rolled),
    (
        "INSERT INTO t OVERRIDING SYSTEM VALUE SELECT * FROM t",
        Rolled,
    ),
    (
        "UPDATE t SET a = u.id FROM u WHERE u.t_id = t.id RETURNING t.*",
        Rolled,
    ),
    ("UPDATE t SET (a, b) = (SELECT 1, 'x')", Rolled),
    ("DELETE FROM t USING u WHERE u.t_id = t.id", Rolled),
    (
        "MERGE INTO t USING u ON t.id = u.t_id WHEN MATCHED THEN UPDATE SET a = 1 WHEN NOT MATCHED THEN INSERT (id) VALUES (u.id)",
        Rolled,
    ),
    (
        "MERGE INTO t USING u ON t.id = u.t_id WHEN NOT MATCHED BY SOURCE THEN DELETE RETURNING merge_action(), t.*",
        Rolled,
    ),
    ("TRUNCATE t, u RESTART IDENTITY CASCADE", Rolled),
    (
        "COPY (SELECT 1) TO '/tmp/corpus.csv' WITH (FORMAT csv, HEADER)",
        Rolled,
    ),
    (
        "COPY t FROM '/tmp/corpus-missing.csv' WITH (FORMAT csv)",
        Rolled,
    ),
    ("COPY t TO STDOUT WITH (FORMAT csv, HEADER)", Never),
    ("COPY t (id, a) FROM STDIN", Never),
    // Definitions.
    (
        "CREATE TABLE g (id int GENERATED ALWAYS AS IDENTITY, d int GENERATED ALWAYS AS (id * 2) STORED, e text COLLATE \"C\" DEFAULT '' CHECK (e <> 'x'))",
        Rolled,
    ),
    (
        "CREATE TABLE x (r int4range, EXCLUDE USING gist (r WITH &&))",
        Rolled,
    ),
    (
        "CREATE TABLE x (a int, b int GENERATED ALWAYS AS (a * 2) VIRTUAL)",
        Rolled,
    ),
    (
        "CREATE TABLE p2 PARTITION OF p FOR VALUES FROM ('2027-01-01') TO ('2028-01-01')",
        Rolled,
    ),
    ("CREATE TABLE h (id int) PARTITION BY HASH (id)", Rolled),
    ("CREATE UNLOGGED TABLE l (a int)", Rolled),
    ("CREATE TEMPORARY TABLE tt (a int) ON COMMIT DROP", Rolled),
    ("CREATE TABLE i (LIKE t INCLUDING ALL)", Rolled),
    ("CREATE TABLE inh () INHERITS (t)", Rolled),
    (
        "CREATE TABLE w WITH (fillfactor = 70) AS SELECT * FROM t WITH NO DATA",
        Rolled,
    ),
    ("CREATE INDEX ON t USING gin (j jsonb_path_ops)", Rolled),
    (
        "CREATE INDEX ix ON t (lower(b)) INCLUDE (a) WHERE a > 0",
        Rolled,
    ),
    ("CREATE UNIQUE INDEX ON t (a) NULLS NOT DISTINCT", Rolled),
    ("CREATE INDEX CONCURRENTLY corpus_ixc ON t (a)", Alone),
    ("DROP INDEX CONCURRENTLY corpus_ixc", Alone),
    (
        "CREATE VIEW vw WITH (security_barrier) AS SELECT * FROM t WITH LOCAL CHECK OPTION",
        Rolled,
    ),
    (
        "CREATE RECURSIVE VIEW rv (n) AS VALUES (1) UNION ALL SELECT n + 1 FROM rv WHERE n < 3",
        Rolled,
    ),
    (
        "CREATE MATERIALIZED VIEW mv2 AS SELECT * FROM t WITH NO DATA",
        Rolled,
    ),
    ("REFRESH MATERIALIZED VIEW mv", Rolled),
    ("REFRESH MATERIALIZED VIEW CONCURRENTLY mv", Rolled),
    (
        "CREATE SCHEMA s2 AUTHORIZATION postgres CREATE TABLE x (a int)",
        Rolled,
    ),
    ("CREATE TYPE pair AS (x int, y text)", Rolled),
    ("CREATE TYPE mood2 AS ENUM ('a', 'b')", Rolled),
    ("CREATE TYPE fr AS RANGE (subtype = float8)", Rolled),
    (
        "CREATE DOMAIN pos AS int NOT NULL CHECK (VALUE > 0)",
        Rolled,
    ),
    ("ALTER TYPE mood ADD VALUE 'c' BEFORE 'a'", Rolled),
    (
        "CREATE SEQUENCE s2 AS int START 10 INCREMENT BY 2 CACHE 5 OWNED BY t.a",
        Rolled,
    ),
    (
        "CREATE FUNCTION add1(x int) RETURNS int LANGUAGE sql IMMUTABLE AS $$ SELECT x + 1 $$",
        Rolled,
    ),
    (
        "CREATE OR REPLACE FUNCTION plp() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN NEW.a := 1; RETURN NEW; END $f$",
        Rolled,
    ),
    (
        "CREATE FUNCTION add2(x int) RETURNS int LANGUAGE sql RETURN x + 2",
        Rolled,
    ),
    (
        "CREATE FUNCTION tf() RETURNS TABLE (a int) LANGUAGE sql AS 'SELECT 1'",
        Rolled,
    ),
    (
        "CREATE PROCEDURE pr() LANGUAGE sql BEGIN ATOMIC INSERT INTO u DEFAULT VALUES; END",
        Rolled,
    ),
    (
        "CREATE AGGREGATE mysum(int) (SFUNC = int4pl, STYPE = int)",
        Rolled,
    ),
    (
        "CREATE OPERATOR === (LEFTARG = int, RIGHTARG = int, FUNCTION = int4eq)",
        Rolled,
    ),
    ("CALL pr0()", Rolled),
    ("DO $$ BEGIN RAISE NOTICE 'x'; END $$", Rolled),
    ("DO LANGUAGE plpgsql $$ BEGIN NULL; END $$", Rolled),
    (
        "CREATE TRIGGER tr BEFORE INSERT ON t FOR EACH ROW WHEN (NEW.a IS NULL) EXECUTE FUNCTION ftr()",
        Rolled,
    ),
    (
        "CREATE EVENT TRIGGER et ON ddl_command_start EXECUTE FUNCTION fevt()",
        Rolled,
    ),
    (
        "CREATE RULE ru AS ON INSERT TO u DO INSTEAD NOTHING",
        Rolled,
    ),
    (
        "CREATE POLICY po ON t FOR SELECT TO PUBLIC USING (a > 0)",
        Rolled,
    ),
    ("ALTER TABLE t ENABLE ROW LEVEL SECURITY", Rolled),
    (
        "ALTER TABLE t ADD COLUMN c int DEFAULT 0, ALTER COLUMN b SET NOT NULL",
        Rolled,
    ),
    (
        "ALTER TABLE t ALTER COLUMN a TYPE bigint USING a::bigint",
        Rolled,
    ),
    ("ALTER TABLE t RENAME COLUMN b TO bb", Rolled),
    (
        "ALTER TABLE IF EXISTS t ADD CONSTRAINT c1 CHECK (a > 0) NOT VALID",
        Rolled,
    ),
    ("ALTER TABLE p DETACH PARTITION p1", Rolled),
    ("ALTER TABLE t SET SCHEMA public", Rolled),
    ("CREATE STATISTICS st (dependencies) ON a, b FROM t", Rolled),
    (
        "CREATE COLLATION ci (provider = icu, locale = 'und-u-ks-level2', deterministic = false)",
        Rolled,
    ),
    (
        "CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA corpus",
        Rolled,
    ),
    (
        "CREATE TEXT SEARCH CONFIGURATION fr2 (COPY = french)",
        Rolled,
    ),
    ("CREATE FOREIGN TABLE ft (a int) SERVER corpus_sv", Rolled),
    ("CREATE PUBLICATION pub FOR TABLE t", Rolled),
    ("COMMENT ON TABLE t IS 'x'", Rolled),
    ("COMMENT ON COLUMN t.a IS 'y'", Rolled),
    (
        "CREATE ROLE corpus_role LOGIN PASSWORD 'x' VALID UNTIL 'infinity'",
        Rolled,
    ),
    (
        "GRANT SELECT ON ALL TABLES IN SCHEMA corpus TO PUBLIC",
        Rolled,
    ),
    ("REVOKE ALL ON t FROM PUBLIC", Rolled),
    (
        "ALTER DEFAULT PRIVILEGES IN SCHEMA corpus GRANT SELECT ON TABLES TO PUBLIC",
        Rolled,
    ),
    ("DROP TABLE IF EXISTS t, u CASCADE", Rolled),
    ("DROP FUNCTION IF EXISTS ftr()", Rolled),
    ("ALTER SYSTEM SET work_mem = '8MB'", Never),
    (
        "CREATE DATABASE corpus_db TEMPLATE template0 ENCODING 'LATIN1' LOCALE 'C'",
        Never,
    ),
    // Transactions and session.
    (
        "BEGIN ISOLATION LEVEL SERIALIZABLE, READ ONLY, DEFERRABLE",
        Rolled,
    ),
    ("START TRANSACTION READ WRITE", Rolled),
    ("COMMIT AND CHAIN", Rolled),
    ("ABORT", Rolled),
    ("SAVEPOINT a", Rolled),
    ("ROLLBACK TO SAVEPOINT a", Rolled),
    ("RELEASE a", Rolled),
    ("PREPARE TRANSACTION 'x'", Rolled),
    ("SET search_path TO corpus, public", Rolled),
    ("SET LOCAL statement_timeout = '5s'", Rolled),
    ("SET TIME ZONE 'UTC'", Rolled),
    (
        "SET SESSION CHARACTERISTICS AS TRANSACTION READ ONLY",
        Rolled,
    ),
    ("RESET ALL", Rolled),
    ("SHOW search_path", Rolled),
    ("SHOW ALL", Rolled),
    ("DISCARD ALL", Alone),
    ("LISTEN ch", Rolled),
    ("NOTIFY ch, 'x'", Rolled),
    ("UNLISTEN *", Rolled),
    ("LOCK TABLE t IN SHARE ROW EXCLUSIVE MODE NOWAIT", Rolled),
    ("PREPARE q (int) AS SELECT $1", Rolled),
    ("EXECUTE q (1)", Rolled),
    ("DEALLOCATE ALL", Rolled),
    ("DECLARE c SCROLL CURSOR WITH HOLD FOR SELECT 1", Rolled),
    ("FETCH FORWARD 2 FROM c", Rolled),
    ("MOVE LAST IN c", Rolled),
    ("CLOSE ALL", Rolled),
    // Maintenance and plans.
    (
        "EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) SELECT * FROM t",
        Rolled,
    ),
    (
        "EXPLAIN (GENERIC_PLAN) SELECT * FROM t WHERE a = $1",
        Rolled,
    ),
    ("EXPLAIN ANALYZE VERBOSE SELECT 1", Rolled),
    ("VACUUM (VERBOSE, ANALYZE) t", Alone),
    ("ANALYZE t", Rolled),
    ("CLUSTER t USING t_pkey", Rolled),
    ("REINDEX TABLE t", Rolled),
    ("CHECKPOINT", Rolled),
    // Not PostgreSQL: a command of psql.
    ("\\d t", Rolled),
];

/// What `sqlparser` makes of `sql`: the kind of its statement, followed by
/// the text it prints when that text reads otherwise; or its error.
fn parsed(sql: &str) -> String {
    let dialect = PostgreSqlDialect {};
    match Parser::parse_sql(&dialect, sql) {
        Err(error) => format!("error: {error}"),
        Ok(statements) => {
            let kinds: Vec<String> = statements
                .iter()
                .map(|statement| {
                    let debug = format!("{statement:?}");
                    let kind = debug
                        .split(|c: char| !c.is_alphanumeric())
                        .next()
                        .unwrap_or_default()
                        .to_string();
                    let printed = statement.to_string();
                    match Parser::parse_sql(&dialect, &printed) {
                        Ok(again) if again.len() == 1 && again[0] == *statement => kind,
                        Ok(_) => format!("{kind}, printed otherwise: {printed}"),
                        Err(error) => format!("{kind}, printed text refused ({error}): {printed}"),
                    }
                })
                .collect();
            kinds.join(" + ")
        }
    }
}

/// Runs `sql` through the simple protocol: `ok`, or the SQLSTATE code of
/// its refusal (42601 a syntax error).
async fn outcome(client: &Client, sql: &str) -> String {
    match client.simple_query(sql).await {
        Ok(_) => "ok".to_string(),
        Err(error) => match error.as_db_error() {
            Some(db) => format!("{} {}", db.code().code(), db.message()),
            None => format!("error {error}"),
        },
    }
}

/// Runs the corpus on the server of `port`: its answer to each statement.
async fn run_corpus(port: u16) -> Vec<String> {
    let session = connect(port).await;
    let client = &session.client;
    client
        .batch_execute(FIXTURE)
        .await
        .expect("fixture of the corpus");
    let mut answers = Vec::new();
    for (sql, run) in CORPUS {
        answers.push(match run {
            Never => "not run".to_string(),
            Alone => outcome(client, sql).await,
            Rolled => {
                client.batch_execute("BEGIN").await.expect("BEGIN");
                let answer = outcome(client, sql).await;
                client.batch_execute("ROLLBACK").await.expect("ROLLBACK");
                answer
            }
        });
        // `DISCARD ALL` and `RESET ALL` forget the path of the session.
        client
            .batch_execute("SET search_path = corpus, public")
            .await
            .expect("search_path");
    }
    client
        .batch_execute(CLEANUP)
        .await
        .expect("cleanup of the corpus");
    answers
}

/// The corpus read by `sqlparser` and run on every server.
pub async fn corpus() {
    let mut columns = Vec::new();
    for (_, port) in SERVERS {
        columns.push(run_corpus(port).await);
    }
    println!("## Corpus: `sqlparser` 0.64 `PostgreSqlDialect` and the servers\n");
    let versions: Vec<&str> = SERVERS.iter().map(|(version, _)| *version).collect();
    println!("| Statement | sqlparser | {} |", versions.join(" | "));
    println!("|---|---|{}", "---|".repeat(versions.len()));
    for (index, (sql, _)) in CORPUS.iter().enumerate() {
        let answers: Vec<String> = columns.iter().map(|column| cell(&column[index])).collect();
        println!(
            "| `{}` | {} | {} |",
            sql.replace('|', "\\|"),
            cell(&parsed(sql)),
            answers.join(" | ")
        );
    }
    println!();
}

/// Places of a query where a keyword may stand, each with the query that
/// puts it there and the SQLSTATE codes by which the server refuses the
/// query for another reason than its syntax (an unknown column or table).
const PLACES: &[(&str, &str, &[&str])] = &[
    ("column", "SELECT {} FROM corpus.t", &["42703"]),
    ("table", "SELECT * FROM {}", &["42P01"]),
    ("label after AS", "SELECT 1 AS {}", &[]),
    ("bare label", "SELECT 1 {}", &[]),
    ("function", "SELECT {}()", &["42883"]),
];

/// Keywords of `pg_get_keywords()` on every server: their number by
/// category, the words each version adds or drops; then, on the most recent
/// server, each place of `PLACES` where the server and `sqlparser`
/// disagree on a keyword.
pub async fn keywords() {
    println!("## Keywords of `pg_get_keywords()`\n");
    let mut lists: Vec<Vec<(String, String)>> = Vec::new();
    for (_, port) in SERVERS {
        let session = connect(port).await;
        let rows = session
            .client
            .query(
                "SELECT word, catcode::text FROM pg_get_keywords() ORDER BY word",
                &[],
            )
            .await
            .expect("keywords");
        lists.push(rows.iter().map(|row| (row.get(0), row.get(1))).collect());
    }
    let versions: Vec<&str> = SERVERS.iter().map(|(version, _)| *version).collect();
    println!("| Category | {} |", versions.join(" | "));
    println!("|---|{}", "---|".repeat(versions.len()));
    for (code, name) in [
        ("U", "unreserved"),
        ("C", "column name"),
        ("T", "type or function name"),
        ("R", "reserved"),
    ] {
        let counts: Vec<String> = lists
            .iter()
            .map(|list| {
                list.iter()
                    .filter(|(_, category)| category == code)
                    .count()
                    .to_string()
            })
            .collect();
        println!("| {code} ({name}) | {} |", counts.join(" | "));
    }
    let totals: Vec<String> = lists.iter().map(|list| list.len().to_string()).collect();
    println!("| all | {} |\n", totals.join(" | "));
    for pair in 1..lists.len() {
        let before = &lists[pair - 1];
        let after = &lists[pair];
        let added: Vec<String> = after
            .iter()
            .filter(|entry| !before.contains(entry))
            .map(|(word, category)| format!("{word} ({category})"))
            .collect();
        let dropped: Vec<String> = before
            .iter()
            .filter(|entry| !after.contains(entry))
            .map(|(word, category)| format!("{word} ({category})"))
            .collect();
        println!(
            "- {} to {}: added or changed {}; dropped or changed {}",
            versions[pair - 1],
            versions[pair],
            if added.is_empty() {
                "none".to_string()
            } else {
                added.join(", ")
            },
            if dropped.is_empty() {
                "none".to_string()
            } else {
                dropped.join(", ")
            }
        );
    }
    println!();

    let (latest, port) = SERVERS[SERVERS.len() - 1];
    let session = connect(port).await;
    let client = &session.client;
    client
        .batch_execute(FIXTURE)
        .await
        .expect("fixture of the keywords");
    let dialect = PostgreSqlDialect {};
    println!("### Keywords where `sqlparser` and PostgreSQL {latest} disagree\n");
    println!(
        "| Place | Accepted by the server, refused by sqlparser | Refused by the server, accepted by sqlparser |"
    );
    println!("|---|---|---|");
    for (place, template, other_codes) in PLACES {
        let mut refused_by_parser = Vec::new();
        let mut accepted_by_parser = Vec::new();
        for (word, category) in lists.last().expect("keywords") {
            let sql = template.replace("{}", word);
            let server = match client.simple_query(&sql).await {
                Ok(_) => true,
                Err(error) => error
                    .as_db_error()
                    .is_some_and(|db| other_codes.contains(&db.code().code())),
            };
            let parser = Parser::parse_sql(&dialect, &sql).is_ok();
            let entry = format!("{word} ({category})");
            match (server, parser) {
                (true, false) => refused_by_parser.push(entry),
                (false, true) => accepted_by_parser.push(entry),
                _ => {}
            }
        }
        println!(
            "| {place} | {} : {} | {} : {} |",
            refused_by_parser.len(),
            refused_by_parser.join(", "),
            accepted_by_parser.len(),
            accepted_by_parser.join(", ")
        );
    }
    client.batch_execute(CLEANUP).await.expect("cleanup");
    println!();
}
