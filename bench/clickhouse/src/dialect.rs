//! `ClickHouseDialect` of `sqlparser`, at the version of Prisme, against the
//! server: each statement of the corpus is parsed by the one, and read by the
//! parser of the other (`EXPLAIN AST`), so that what only the server reads is
//! known.

use sqlparser::dialect::ClickHouseDialect;
use sqlparser::parser::Parser;

use crate::http::Http;

/// Statements of ClickHouse, from the syntax of its documentation.
const CORPUS: &str = include_str!("corpus.sql");

/// Prints the statements that `sqlparser` and the server do not read alike.
pub async fn corpus(http: &Http) {
    let statements: Vec<&str> = CORPUS
        .split(";\n")
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect();
    let mut counts = [0; 4];
    for sql in &statements {
        let parsed = Parser::parse_sql(&ClickHouseDialect {}, sql);
        let answer = http.run(&format!("EXPLAIN AST {sql}"), &[]).await;
        let read = answer.header("exception-code") != Some("62");
        counts[usize::from(parsed.is_ok()) * 2 + usize::from(read)] += 1;
        if let (Err(error), true) = (&parsed, read) {
            println!("- server only: `{}` → {error}", sql.replace('\n', " "));
        } else if !read {
            println!("- refused by the server: `{}` {}", sql, answer.text(160));
        }
    }
    println!(
        "- {} statements: both {}, server only {}, sqlparser only {}, none {}",
        statements.len(),
        counts[3],
        counts[1],
        counts[2],
        counts[0]
    );
    let keywords = http.run("SELECT count() FROM system.keywords", &[]).await;
    println!("- system.keywords: {}", keywords.text(120));
}
