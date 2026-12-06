//! The dialects of MySQL and MariaDB, read by `sqlparser` with a parser of
//! their own (`parser`, for the compound time units and the lexical modes of
//! a session), and the statements and table options `sqlparser` misses
//! (`statements`, `table_options`).

pub(crate) mod parser;
pub(crate) mod statements;
pub(crate) mod table_options;
