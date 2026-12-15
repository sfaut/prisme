//! Names and texts written into the SQL of the engines that follow the
//! standard quoting (SQLite, DuckDB, PostgreSQL): a name between double quotes, a text
//! between single quotes, each quote they hold doubled. MySQL and MariaDB
//! quote their names their own way, in their connector.

/// `name` between double quotes, those it holds doubled.
pub(crate) fn quoted_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `text` as a string literal, between single quotes, those it holds
/// doubled.
pub(crate) fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_the_quotes_held() {
        assert_eq!(quoted_name(r#"my "table""#), r#""my ""table""""#);
        assert_eq!(literal("it's"), "'it''s'");
    }
}
