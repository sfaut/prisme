//! Functions of DuckDB that do more than compute a value, for the write
//! switches (`classify.rs`): those that write a file or a database, change a
//! setting of security, run a text, or write outside DuckDB.
//!
//! Those of the library are measured on DuckDB 2.0.1, from the list of its
//! functions (`duckdb_functions()`, `docs/reference/SQL-COMPARISON.md`, section
//! 7). Those of the extensions, which Prisme does not ship, come from their
//! documentation (<https://duckdb.org/docs/2.0/core_extensions/overview>),
//! and the list is reviewed with each version of DuckDB (decision 29 of
//! `docs/roadmaps/DUCKDB.md`): a function of an extension that writes outside
//! DuckDB, or runs a text on another engine, needs the switch "Extensions".
//! A function missing from the list is read as a computation.

/// What a function does beyond its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FunctionRole {
    /// Writes the file of a database (`checkpoint`): switch "Maintenance".
    Maintenance,
    /// Changes the journal or the profiling of the instance, which may
    /// write files (`enable_logging`): switch "Réglages de sécurité".
    SecuritySettings,
    /// Changes a state DuckDB keeps, yet needs no switch, by decision
    /// (`docs/roadmaps/DUCKDB.md`, decisions 32 and 33): a sequence advanced or
    /// set (`nextval`, `setval`), which DuckDB refuses in a read-only
    /// transaction; an external resource of 2.0 registered, created or
    /// destroyed (`create_external_resource`). Listed so that putting them
    /// under a switch later only takes a change of their role here and in
    /// `duckdb/classify.rs` (`Functions::called`).
    Free,
    /// Runs the query written in its first argument (`query`): its text is
    /// classified in turn, refused unless it is a literal.
    Query,
    /// Function of an extension that writes outside DuckDB, or changes how
    /// DuckDB reads a text (`postgres_execute`, `add_grammar_extension`):
    /// switch "Extensions".
    Extensions,
    /// Refused: runs a statement Prisme cannot read
    /// (`json_execute_serialized_sql`), or reads raw memory (`arrow_scan`).
    Forbidden,
}

/// Functions of the library, in lowercase, with their role: the list the
/// connector checks against the library (`duckdb_functions()`).
const LIBRARY_FUNCTIONS: [(&str, FunctionRole); 20] = {
    use FunctionRole::*;
    [
        ("add_grammar_extension", Extensions),
        ("arrow_scan", Forbidden),
        ("arrow_scan_dumb", Forbidden),
        ("checkpoint", Maintenance),
        ("create_external_resource", Free),
        ("deregister_external_resource", Free),
        ("destroy_external_resource", Free),
        ("disable_logging", SecuritySettings),
        ("disable_profiling", SecuritySettings),
        ("enable_logging", SecuritySettings),
        ("enable_profiling", SecuritySettings),
        ("force_checkpoint", Maintenance),
        ("json_execute_serialized_sql", Forbidden),
        ("nextval", Free),
        ("query", Query),
        ("register_external_resource", Free),
        ("register_external_resource_type", Free),
        ("remove_grammar_extension", Extensions),
        ("setval", Free),
        ("truncate_duckdb_logs", SecuritySettings),
    ]
};

/// Functions of the extensions, in lowercase, with their role.
const EXTENSION_FUNCTIONS: [(&str, FunctionRole); 21] = {
    use FunctionRole::*;
    [
        // Extension ducklake: maintenance of a DuckLake.
        ("ducklake_cleanup_old_files", Extensions),
        ("ducklake_delete_orphaned_files", Extensions),
        ("ducklake_expire_snapshots", Extensions),
        ("ducklake_flush_inlined_data", Extensions),
        ("ducklake_merge_adjacent_files", Extensions),
        ("ducklake_rewrite_data_files", Extensions),
        ("ducklake_set_commit_message", Extensions),
        ("ducklake_set_option", Extensions),
        // Extension iceberg: changes of a catalog.
        ("iceberg_rewrite_data_files", Extensions),
        ("iceberg_rollback_to_snapshot", Extensions),
        ("iceberg_to_ducklake", Extensions),
        ("remove_iceberg_schema_properties", Extensions),
        ("remove_iceberg_table_properties", Extensions),
        ("set_iceberg_schema_properties", Extensions),
        ("set_iceberg_table_properties", Extensions),
        // Extension mysql: texts run on the server, which DuckDB does not read.
        ("mysql_execute", Extensions),
        ("mysql_query", Extensions),
        // Extension postgres: texts run on the server, pool of connections.
        ("postgres_configure_pool", Extensions),
        ("postgres_execute", Extensions),
        ("postgres_query", Extensions),
        // Extension sqlite: attachment, replaced by `ATTACH`.
        ("sqlite_attach", Extensions),
    ]
};

/// Names of the functions of the library Prisme gives a role.
pub fn library_functions() -> impl Iterator<Item = &'static str> {
    LIBRARY_FUNCTIONS.iter().map(|(name, _)| *name)
}

/// Role of the function `name` (in lowercase), `None` for a computation.
pub(crate) fn function_role(name: &str) -> Option<FunctionRole> {
    LIBRARY_FUNCTIONS
        .iter()
        .chain(&EXTENSION_FUNCTIONS)
        .find(|(function, _)| *function == name)
        .map(|(_, role)| *role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_are_distinct() {
        let names: std::collections::BTreeSet<_> = LIBRARY_FUNCTIONS
            .iter()
            .chain(&EXTENSION_FUNCTIONS)
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            names.len(),
            LIBRARY_FUNCTIONS.len() + EXTENSION_FUNCTIONS.len()
        );
    }

    #[test]
    fn gives_each_function_its_role() {
        assert_eq!(function_role("checkpoint"), Some(FunctionRole::Maintenance));
        assert_eq!(
            function_role("postgres_execute"),
            Some(FunctionRole::Extensions)
        );
        assert_eq!(function_role("query"), Some(FunctionRole::Query));
        assert_eq!(function_role("nextval"), Some(FunctionRole::Free));
        assert_eq!(function_role("arrow_scan"), Some(FunctionRole::Forbidden));
        assert_eq!(function_role("read_csv"), None);
        assert_eq!(function_role("upper"), None);
    }
}
