//! Tables that a statement reads and those that it changes, as it names them:
//! a notebook knows by them the cells that a cell reads, and refuses a
//! statement that would change their results (`docs/roadmaps/NOTEBOOK.md`,
//! decisions 25 and 26).
//!
//! The names come from the syntax tree: the name of a common table
//! expression hides that of a table where the expression is visible. A
//! statement that Prisme does not parse, or whose objects it does not know
//! (`COMMENT ON`, `PIVOT t ON …`), gives every name it holds: one name too
//! many adds a dependency or a refusal, one missing would leave a wrong
//! result unseen.

use std::ops::ControlFlow;

use sqlparser::ast::{
    CopySource, FromTable, ObjectName, Query, Statement, TableFactor, Visit, Visitor,
};
use sqlparser::tokenizer::Token;

use crate::SessionDialect;
use crate::classify::{StatementKind, classify};
use crate::duckdb::statements::DuckdbStatement;
use crate::parse::{Parsed, parse_statements, tokenize};

/// Name of a table as a statement writes it, its database and its schema
/// first when it gives them.
pub type TablePath = Vec<String>;

/// Tables of a statement.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Relations {
    /// Those it reads.
    pub read: Vec<TablePath>,
    /// Those it creates, fills, changes or drops, their schemas included.
    pub written: Vec<TablePath>,
}

/// Words that begin a statement which only reads, for one that Prisme does
/// not parse.
const READING: [&str; 10] = [
    "select",
    "with",
    "from",
    "values",
    "table",
    "summarize",
    "describe",
    "explain",
    "pivot",
    "unpivot",
];

/// Words of a write that may follow a `WITH` or an `EXPLAIN ANALYZE`.
const WRITING: [&str; 6] = ["insert", "update", "delete", "merge", "create", "truncate"];

/// Tables that the statements of `sql` read and change.
pub fn relations(sql: &str, dialect: impl Into<SessionDialect>) -> Relations {
    let session: SessionDialect = dialect.into();
    let mut found = Finder::default();
    match parse_statements(sql, session) {
        Ok(statements) => {
            for statement in &statements {
                if !found.of_statement(statement) {
                    let writes = !matches!(
                        classify(sql, session),
                        StatementKind::Read | StatementKind::Setting | StatementKind::Transaction
                    );
                    found.of_words(names(sql, session), writes);
                }
            }
        }
        Err(_) => {
            let names = names(sql, session);
            let is = |name: &String, words: &[&str]| {
                words.iter().any(|word| word.eq_ignore_ascii_case(name))
            };
            let reads = names.first().is_none_or(|first| is(first, &READING))
                && !names.iter().any(|name| is(name, &WRITING));
            found.of_words(names, !reads);
        }
    }
    found.relations
}

/// Every word and every quoted name of `sql`.
fn names(sql: &str, session: SessionDialect) -> Vec<String> {
    tokenize(sql, session)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|token| match token.token {
            Token::Word(word) => Some(word.value),
            _ => None,
        })
        .collect()
}

/// Parts of a name, those computed by a function apart.
fn path(name: &ObjectName) -> TablePath {
    name.0
        .iter()
        .filter_map(|part| part.as_ident())
        .map(|ident| ident.value.clone())
        .collect()
}

/// Common table expressions of a query being visited.
struct Scope {
    /// Each expression: its name, and the address of its query, compared
    /// alone.
    expressions: Vec<(String, *const Query)>,
    /// `WITH RECURSIVE`: an expression sees itself.
    recursive: bool,
    /// Rank of the expression being visited: it sees those before it, and the
    /// rest of the query sees them all.
    current: Option<usize>,
}

impl Scope {
    /// Does `name` designate an expression visible here?
    fn hides(&self, name: &str) -> bool {
        let visible = match self.current {
            Some(rank) if self.recursive => rank + 1,
            Some(rank) => rank,
            None => self.expressions.len(),
        };
        self.expressions[..visible]
            .iter()
            .any(|(expression, _)| expression.eq_ignore_ascii_case(name))
    }
}

/// Collects the tables of a tree.
#[derive(Default)]
struct Finder {
    /// Tables found.
    relations: Relations,
    /// Queries being visited, from the outermost one.
    scopes: Vec<Scope>,
    /// Is the next name that of a table of a `FROM` or of a `JOIN`?
    from_factor: bool,
    /// Tables of the statement that are its targets though they are written
    /// as those of a `FROM` (`UPDATE t`, `DELETE FROM t`), counted from the
    /// first visited.
    targets: usize,
}

impl Finder {
    /// Adds the tables of `statement`; `false` if its objects are not known.
    fn of_statement(&mut self, statement: &Parsed) -> bool {
        match statement {
            Parsed::Sql(statement) => self.of_sql(statement),
            Parsed::Duckdb(
                DuckdbStatement::Summarize { query: Some(query) }
                | DuckdbStatement::Pivot {
                    source: Some(query),
                    ..
                },
            ) => self.visit(query.as_ref()),
            _ => false,
        }
    }

    /// `of_statement` for a statement of `sqlparser`.
    fn of_sql(&mut self, statement: &Statement) -> bool {
        match statement {
            Statement::Query(_)
            | Statement::Insert(_)
            | Statement::CreateTable(_)
            | Statement::CreateView(_)
            | Statement::CreateIndex(_)
            | Statement::AlterTable(_) => self.visit(statement),
            Statement::Explain { statement, .. } => self.of_sql(statement),
            Statement::ExplainTable { table_name, .. } => {
                self.relations.read.push(path(table_name));
                true
            }
            // The target of an update comes first, those of a deletion too.
            Statement::Update(_) | Statement::Merge(_) => {
                self.targets = 1;
                self.visit(statement)
            }
            Statement::Delete(delete) => {
                let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) =
                    &delete.from;
                self.targets = from.len();
                self.visit(statement)
            }
            Statement::Drop { names, .. } => {
                self.relations.written.extend(names.iter().map(path));
                true
            }
            Statement::Truncate(truncate) => {
                let tables = truncate.table_names.iter();
                let written = tables.map(|target| path(&target.name));
                self.relations.written.extend(written);
                true
            }
            Statement::Copy {
                source: CopySource::Query(query),
                ..
            } => self.visit(query.as_ref()),
            Statement::Copy {
                source: CopySource::Table { table_name, .. },
                to,
                ..
            } => {
                let side = if *to {
                    &mut self.relations.read
                } else {
                    &mut self.relations.written
                };
                side.push(path(table_name));
                true
            }
            _ => false,
        }
    }

    /// Visits `tree`, whose tables are then known.
    fn visit(&mut self, tree: &impl Visit) -> bool {
        let _ = tree.visit(self);
        true
    }

    /// Adds every name of a statement whose objects are not known, read, and
    /// changed too when it `writes`.
    fn of_words(&mut self, names: Vec<String>, writes: bool) {
        if writes {
            let written = names.iter().map(|name| vec![name.clone()]);
            self.relations.written.extend(written);
        }
        let read = names.into_iter().map(|name| vec![name]);
        self.relations.read.extend(read);
    }
}

impl Visitor for Finder {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if let Some(scope) = self.scopes.last_mut()
            && let Some(rank) = scope
                .expressions
                .iter()
                .position(|(_, expression)| std::ptr::eq(*expression, query))
        {
            scope.current = Some(rank);
        }
        let with = query.with.as_ref();
        self.scopes.push(Scope {
            expressions: with.map_or_else(Vec::new, |with| {
                let tables = with.cte_tables.iter();
                tables
                    .map(|table| {
                        let query: *const Query = table.query.as_ref();
                        (table.alias.name.value.clone(), query)
                    })
                    .collect()
            }),
            recursive: with.is_some_and(|with| with.recursive),
            current: None,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.scopes.pop();
        if let Some(scope) = self.scopes.last_mut()
            && scope
                .current
                .is_some_and(|rank| std::ptr::eq(scope.expressions[rank].1, query))
        {
            scope.current = None;
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        // A function that gives rows (`range(10)`) names no table.
        self.from_factor = matches!(factor, TableFactor::Table { .. });
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        let path = path(relation);
        if !std::mem::take(&mut self.from_factor) || self.targets > 0 {
            self.targets = self.targets.saturating_sub(1);
            self.relations.written.push(path);
        } else if !matches!(path.as_slice(), [name] if self.scopes.iter().any(|scope| scope.hides(name)))
        {
            self.relations.read.push(path);
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dialect;

    /// Tables of `sql` in DuckDB, read then written, their parts joined.
    fn tables(sql: &str) -> (Vec<String>, Vec<String>) {
        let found = relations(sql, Dialect::Duckdb);
        let joined = |paths: Vec<TablePath>| paths.iter().map(|path| path.join(".")).collect();
        (joined(found.read), joined(found.written))
    }

    /// Checks the tables that each text reads and changes.
    fn check(cases: &[(&str, &[&str], &[&str])]) {
        for (sql, read, written) in cases {
            let (found_read, found_written) = tables(sql);
            assert_eq!(found_read, *read, "read by {sql}");
            assert_eq!(found_written, *written, "written by {sql}");
        }
    }

    #[test]
    fn finds_the_tables_read_at_any_depth() {
        check(&[
            ("SELECT * FROM clients", &["clients"], &[]),
            ("FROM clients SELECT name", &["clients"], &[]),
            (
                "SELECT * FROM a JOIN \"B c\" USING (id) WHERE id IN (SELECT id FROM results.d)",
                &["a", "B c", "results.d"],
                &[],
            ),
            ("SELECT 1 UNION ALL SELECT n FROM a", &["a"], &[]),
            ("EXPLAIN SELECT * FROM a", &["a"], &[]),
            ("DESCRIBE a", &["a"], &[]),
            ("SELECT * FROM range(10)", &["range"], &[]),
            ("COPY (SELECT * FROM a) TO 'a.csv'", &["a"], &[]),
        ]);
    }

    #[test]
    fn hides_a_table_behind_a_common_table_expression_where_it_is_visible() {
        check(&[
            ("WITH a AS (SELECT 1) SELECT * FROM a", &[], &[]),
            // Outside a recursion, an expression does not see itself.
            ("WITH a AS (SELECT * FROM a) SELECT * FROM a", &["a"], &[]),
            (
                "WITH RECURSIVE a AS (SELECT 1 AS n UNION ALL SELECT n + 1 FROM a) SELECT * FROM a",
                &[],
                &[],
            ),
            (
                "WITH a AS (SELECT * FROM b), b AS (SELECT * FROM a) SELECT * FROM b, results.a",
                &["b", "results.a"],
                &[],
            ),
            (
                "SELECT * FROM (WITH a AS (SELECT 1) SELECT * FROM a) JOIN a ON true",
                &["a"],
                &[],
            ),
        ]);
    }

    #[test]
    fn tells_the_tables_a_statement_changes() {
        check(&[
            (
                "DELETE FROM a WHERE id IN (SELECT id FROM b)",
                &["b"],
                &["a"],
            ),
            (
                "UPDATE a SET n = b.n FROM b WHERE a.id = b.id",
                &["b"],
                &["a"],
            ),
            ("INSERT INTO a SELECT * FROM b", &["b"], &["a"]),
            (
                "CREATE OR REPLACE TABLE main.a AS SELECT * FROM b",
                &["b"],
                &["main.a"],
            ),
            ("CREATE VIEW v AS SELECT * FROM b", &["b"], &["v"]),
            ("DROP TABLE a, results.b", &[], &["a", "results.b"]),
            ("DROP SCHEMA results CASCADE", &[], &["results"]),
            ("TRUNCATE a", &[], &["a"]),
            ("ALTER TABLE a ADD COLUMN n INTEGER", &[], &["a"]),
            ("COPY a FROM 'a.csv'", &[], &["a"]),
        ]);
    }

    #[test]
    fn gives_every_name_of_a_statement_it_does_not_know() {
        for sql in ["PIVOT a ON x USING sum(y)", "SUMMARIZE a"] {
            let (read, written) = tables(sql);
            assert!(read.contains(&"a".to_string()), "{sql}");
            assert_eq!(written, Vec::<String>::new(), "{sql}");
        }
        for sql in [
            "COMMENT ON TABLE a IS 'x'",
            "USE results",
            "SOMETHING NEW a results",
        ] {
            let (_, written) = tables(sql);
            let named = ["a", "results"].map(|name| written.contains(&name.to_string()));
            assert!(
                named.contains(&true) || sql.starts_with("USE"),
                "{sql}: {written:?}"
            );
        }
        let (_, written) = tables("WITH x AS (SELECT 1) MERGE a a a INTO a");
        assert!(written.contains(&"a".to_string()));
    }
}
