//! Catalog: the columns of the system tables that the navigator will read,
//! and the queries it will send, on a demo database.

use crate::http::Http;

/// System tables of the navigator.
const TABLES: &str = "'databases','tables','columns','data_skipping_indices','projections',\
                      'dictionaries','functions','roles','users','mutations','processes','settings',\
                      'parts','constraints','keywords'";

/// Statements that make the demo database.
const DEMO: [&str; 9] = [
    "DROP DATABASE IF EXISTS measures_catalog",
    "CREATE DATABASE measures_catalog COMMENT 'demo'",
    "CREATE TABLE measures_catalog.t (a UInt64 COMMENT 'key', b LowCardinality(Nullable(String)) DEFAULT 'x' CODEC(ZSTD(3)), \
     d DateTime, e String TTL d + INTERVAL 1 DAY, m UInt64 MATERIALIZED a + 1, l UInt64 ALIAS a + 2, \
     INDEX i b TYPE set(10) GRANULARITY 4, PROJECTION p (SELECT d ORDER BY d), CONSTRAINT c CHECK a > 0) \
     ENGINE = MergeTree PARTITION BY toYYYYMM(d) PRIMARY KEY a ORDER BY (a, d) TTL d + INTERVAL 1 MONTH COMMENT 'table'",
    "INSERT INTO measures_catalog.t (a, b, d) SELECT number + 1, 'x', now() FROM numbers(100)",
    "CREATE VIEW measures_catalog.v AS SELECT a FROM measures_catalog.t",
    "CREATE MATERIALIZED VIEW measures_catalog.mv ENGINE = MergeTree ORDER BY a AS SELECT a FROM measures_catalog.t",
    "CREATE DICTIONARY measures_catalog.d (a UInt64, b String) PRIMARY KEY a SOURCE(CLICKHOUSE(DB 'measures_catalog' TABLE 't')) LAYOUT(FLAT()) LIFETIME(300)",
    "DROP FUNCTION IF EXISTS measures_function",
    "CREATE FUNCTION measures_function AS (x) -> x + 1",
];

/// Queries of the navigator.
const QUERIES: [&str; 8] = [
    "SELECT name, engine, comment FROM system.databases ORDER BY name",
    "SELECT name, engine, total_rows, total_bytes, partition_key, sorting_key, primary_key, sampling_key, comment, is_temporary FROM system.tables WHERE database = 'measures_catalog' ORDER BY name",
    "SELECT name, type, default_kind, default_expression, compression_codec, comment, is_in_primary_key, is_in_sorting_key, is_in_partition_key FROM system.columns WHERE database = 'measures_catalog' AND table = 't' ORDER BY position",
    "SELECT name, type_full, expr, granularity FROM system.data_skipping_indices WHERE database = 'measures_catalog'",
    "SELECT name, type, sorting_key, query FROM system.projections WHERE database = 'measures_catalog'",
    "SELECT name, status, origin, type, key.names, attribute.names, source, comment FROM system.dictionaries WHERE database = 'measures_catalog'",
    "SELECT name, is_aggregate, create_query, origin FROM system.functions WHERE origin != 'System'",
    "SELECT create_table_query FROM system.tables WHERE database = 'measures_catalog' AND name = 't'",
];

/// Prints the columns of the system tables, then the answers of the queries.
pub async fn catalog(http: &Http) {
    let columns = format!(
        "SELECT table, arrayStringConcat(arraySort(groupArray(name)), ' ') FROM system.columns \
         WHERE database = 'system' AND table IN ({TABLES}) GROUP BY table ORDER BY table"
    );
    for line in http.run(&columns, &[]).await.text(20_000).split('⏎') {
        println!("- columns {line}");
    }
    for sql in DEMO {
        let answer = http.run(sql, &[]).await;
        if answer.status != 200 {
            println!("- demo: {sql} → {}", answer.text(300));
        }
    }
    for sql in QUERIES {
        let answer = http.run(sql, &[]).await;
        println!("- {sql}\n  → {} {}", answer.status, answer.text(1500));
    }
    http.run("DROP DATABASE measures_catalog", &[]).await;
    http.run("DROP FUNCTION measures_function", &[]).await;
}
