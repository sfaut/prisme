//! Errors of DuckDB in the neutral forms of `crate::failure`
//! (`docs/roadmaps/DUCKDB.md`, decisions 21 and 37).
//!
//! An error of the library carries a code of the C interface v2
//! (`DuckDBError`, `DatabaseCatalog`), which types it, and a message that
//! starts with the name DuckDB gives its type (`Catalog Error: ...`,
//! `docs/reference/SQL-COMPARISON.md`, section 7, "Through `duckdb-neo`"): an
//! answer of the engine (`FailureCause::Engine`), its code from the C
//! interface, its name from the message, which the interface shows ("DuckDB a
//! répondu (Catalog Error)"). An error of the C interface itself (`Api`, a
//! handle misused) is the driver's.

use duckdb_neo::Error;
use duckdb_neo::error::DuckDBError;

use crate::api::ConnectorError;
use crate::failure::{DriverError, FailureCause};

impl From<Error> for ConnectorError {
    fn from(error: Error) -> Self {
        Self::Query(cause(&error))
    }
}

/// End of the name of the type that starts a message of the engine
/// (`Catalog Error: `).
const TYPE_END: &str = " Error: ";

/// Text that explains an error of `duckdb-neo`: the answer of the engine,
/// typed by its code (`DatabaseCatalog`) and named as DuckDB names it
/// (`Catalog Error`), or the message of the driver.
pub(super) fn cause(error: &Error) -> FailureCause {
    if matches!(error.code, DuckDBError::Api | DuckDBError::None) {
        return FailureCause::Driver {
            message: error.to_string(),
        };
    }
    let code = format!("{:?}", error.code);
    let (name, message) = match error.message.split_once(TYPE_END) {
        Some((kind, rest)) if is_type(kind) => (format!("{kind} Error"), rest.to_string()),
        _ => (code.clone(), error.message.clone()),
    };
    FailureCause::engine(code, name, message)
}

/// Is `kind` the name of a type of error of the engine: words of letters,
/// spaces between them (`Catalog`, `Invalid Input`, `TransactionContext`)?
fn is_type(kind: &str) -> bool {
    !kind.is_empty()
        && kind
            .split(' ')
            .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic()))
}

impl DriverError for Error {
    fn cause(&self) -> FailureCause {
        cause(self)
    }

    /// Stopped by the interruption of the connection (`RuntimeInterrupt`).
    fn interrupted(&self) -> bool {
        self.code == DuckDBError::RuntimeInterrupt
    }

    fn not_a_database(&self) -> bool {
        self.message.contains("is not a valid DuckDB database file")
    }
}

#[cfg(test)]
mod tests {
    use duckdb_neo::Parameters;
    use duckdb_neo::environment::{Environment, StorageLocation};

    use super::*;
    use crate::failure::EngineAnswer;

    /// Error of `sql` on a database in memory.
    fn error_of(sql: &str) -> Error {
        Environment::new()
            .unwrap()
            .open(StorageLocation::InMemory)
            .unwrap()
            .connect()
            .unwrap()
            .execute(sql, Parameters::None)
            .unwrap_err()
    }

    #[test]
    fn types_an_answer_of_the_engine_by_its_code() {
        let FailureCause::Engine(answer) = cause(&error_of("SELECT * FROM missing")) else {
            panic!("an answer of the engine");
        };
        let EngineAnswer {
            code,
            name,
            message,
            ..
        } = *answer;
        assert_eq!(
            (code.as_str(), name.as_str()),
            ("DatabaseCatalog", "Catalog Error")
        );
        assert!(
            message.starts_with("Table with name missing does not exist"),
            "{message}"
        );
        let FailureCause::Engine(answer) = cause(&error_of("SELECT CAST('x' AS INTEGER)")) else {
            panic!("an answer of the engine");
        };
        let EngineAnswer { code, name, .. } = *answer;
        assert_eq!(
            (code.as_str(), name.as_str()),
            ("TypeConversion", "Conversion Error")
        );
    }

    #[test]
    fn tells_a_file_that_is_not_a_database() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("text.duckdb");
        std::fs::write(&path, "x".repeat(5000)).unwrap();
        let error = Environment::new()
            .unwrap()
            .open(StorageLocation::OnDisk(path.to_string_lossy().into_owned()))
            .unwrap_err();
        assert!(error.not_a_database(), "{error}");
        assert!(!error_of("SELECT 1 +").not_a_database());
    }
}
