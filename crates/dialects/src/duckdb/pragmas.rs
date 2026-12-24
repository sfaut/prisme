//! Role of each pragma and of each setting of DuckDB, for the write switches
//! (`classify.rs`), measured on DuckDB 2.0.1 (`docs/reference/SQL-COMPARISON.md`,
//! section 7).
//!
//! DuckDB reads two forms of `PRAGMA`. `PRAGMA name = value` sets the
//! setting `name`, as `SET name = value` does, and fails on an unknown
//! setting. `PRAGMA name` and `PRAGMA name(arguments)` call the pragma
//! function `name`, and fail on an unknown one: a setting has no such form
//! (`PRAGMA threads` fails). Prisme keeps a closed list of the pragma
//! functions of the library it ships, each with its role, and refuses any
//! other, those of the extensions included (`create_fts_index`), save those
//! that write outside DuckDB, under the switch "Extensions".
//!
//! Almost every setting of DuckDB is global, shared by the connections of
//! the instance, hence by the editors of a connection: a `SET` changes it for
//! all of them. The settings of security (decision 3 of
//! `docs/roadmaps/DUCKDB.md`) are those that open the files, the extensions, the
//! secrets or the network beyond what Prisme set when the instance opened:
//! changing them needs the switch "Réglages de sécurité".

/// What a pragma function does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PragmaRole {
    /// Reads: lists, sizes, versions.
    Read,
    /// Switches a setting that is no setting of security (`enable_progress_bar`).
    Setting,
    /// Writes the file of a database (`force_checkpoint`): switch "Maintenance".
    Maintenance,
    /// Copies a database into another (`copy_database`), as
    /// `COPY FROM DATABASE`.
    CopyDatabase,
    /// Imports a database exported (`import_database`), as `IMPORT DATABASE`.
    ImportDatabase,
    /// Pragma of an extension that writes (`create_fts_index`): switch
    /// "Extensions".
    Extensions,
}

/// Pragma functions that read, with or without an argument.
const READ_PRAGMAS: [&str; 15] = [
    "collations",
    "database_list",
    "database_size",
    "extension_versions",
    "functions",
    "metadata_info",
    "platform",
    "show",
    "show_databases",
    "show_tables",
    "show_tables_expanded",
    "storage_info",
    "table_info",
    "user_agent",
    "version",
];

/// Pragma functions that switch a setting that is no setting of security.
/// `add_parquet_key` keeps a key of encryption in the instance, for the
/// Parquet files it reads and writes.
const SETTING_PRAGMAS: [&str; 19] = [
    "add_parquet_key",
    "disable_checkpoint_on_shutdown",
    "disable_object_cache",
    "disable_optimizer",
    "disable_print_progress_bar",
    "disable_profile",
    "disable_profiling",
    "disable_progress_bar",
    "disable_verification",
    "disable_verify_parallelism",
    "enable_checkpoint_on_shutdown",
    "enable_object_cache",
    "enable_optimizer",
    "enable_print_progress_bar",
    "enable_profile",
    "enable_profiling",
    "enable_progress_bar",
    "enable_verification",
    "verify_parallelism",
];

/// Pragma functions of the extensions that write in the database
/// (`docs/reference/SQL-COMPARISON.md`, section 7): full-text search, vector search.
const EXTENSION_PRAGMAS: [&str; 3] = ["create_fts_index", "drop_fts_index", "hnsw_compact_index"];

/// Pragma functions of the library that write or copy a database, each
/// with its role.
const WRITE_PRAGMAS: [(&str, PragmaRole); 3] = [
    ("force_checkpoint", PragmaRole::Maintenance),
    ("copy_database", PragmaRole::CopyDatabase),
    ("import_database", PragmaRole::ImportDatabase),
];

/// Pragma functions of the library refused: `json_execute_serialized_sql`
/// runs a statement written in JSON, and nothing tells what it does.
const REFUSED_PRAGMAS: [&str; 1] = ["json_execute_serialized_sql"];

/// Pragma functions of the library Prisme ships, known or refused: the list
/// the connector checks against the library (`duckdb_functions()`).
pub fn library_pragmas() -> Vec<&'static str> {
    [&READ_PRAGMAS[..], &SETTING_PRAGMAS, &REFUSED_PRAGMAS]
        .concat()
        .into_iter()
        .chain(WRITE_PRAGMAS.iter().map(|(name, _)| *name))
        .collect()
}

/// Role of the pragma function `name` (in lowercase); `None` for a pragma
/// Prisme does not know or refuses (`REFUSED_PRAGMAS`).
pub(crate) fn pragma_role(name: &str) -> Option<PragmaRole> {
    if READ_PRAGMAS.contains(&name) {
        Some(PragmaRole::Read)
    } else if SETTING_PRAGMAS.contains(&name) {
        Some(PragmaRole::Setting)
    } else if EXTENSION_PRAGMAS.contains(&name) {
        Some(PragmaRole::Extensions)
    } else {
        WRITE_PRAGMAS
            .iter()
            .find(|(pragma, _)| *pragma == name)
            .map(|(_, role)| *role)
    }
}

/// Settings of security: the protections of the files, the installation of
/// the extensions, the secrets, the folders and files DuckDB writes in, the
/// proxy of the network. A `SET`, `RESET` or `PRAGMA name = value` of one of
/// them needs the switch "Réglages de sécurité".
const SECURITY_SETTINGS: [&str; 35] = [
    // Protections of the files and of the configuration.
    "access_mode",
    "allowed_configs",
    "allowed_directories",
    "allowed_paths",
    "disabled_filesystems",
    "enable_external_access",
    "lock_configuration",
    // Extensions.
    "allow_community_extensions",
    "allow_extension_repositories",
    "allow_extensions_metadata_mismatch",
    "allow_parser_override_extension",
    "allow_unsigned_extensions",
    "autoinstall_extension_repository",
    "autoinstall_known_extensions",
    "autoload_known_extensions",
    "custom_extension_repository",
    "extension_directories",
    "extension_directory",
    "extension_repository_directory",
    // Secrets.
    "allow_persistent_secrets",
    "allow_unredacted_secrets",
    "default_secret_storage",
    "secret_directory",
    // Folders and files DuckDB writes in or reads from by itself.
    "file_search_path",
    "home_directory",
    "log_query_path",
    "logging_mode",
    "logging_sink",
    "profile_output",
    "profiling_output",
    "temp_directory",
    // Network.
    "http_proxy",
    "http_proxy_password",
    "http_proxy_username",
    "redact_http_logs",
];

/// Settings of security, the list the connector checks against the library
/// (`duckdb_settings()`).
pub fn security_settings() -> &'static [&'static str] {
    &SECURITY_SETTINGS
}

/// Is `name` (in any case) a setting of security?
pub(crate) fn is_security_setting(name: &str) -> bool {
    SECURITY_SETTINGS
        .iter()
        .any(|setting| setting.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_each_pragma_its_role() {
        assert_eq!(pragma_role("table_info"), Some(PragmaRole::Read));
        assert_eq!(
            pragma_role("enable_progress_bar"),
            Some(PragmaRole::Setting)
        );
        assert_eq!(
            pragma_role("force_checkpoint"),
            Some(PragmaRole::Maintenance)
        );
        assert_eq!(pragma_role("copy_database"), Some(PragmaRole::CopyDatabase));
        assert_eq!(
            pragma_role("import_database"),
            Some(PragmaRole::ImportDatabase)
        );
        assert_eq!(
            pragma_role("create_fts_index"),
            Some(PragmaRole::Extensions)
        );
        assert_eq!(pragma_role("json_execute_serialized_sql"), None);
        assert_eq!(pragma_role("threads"), None);
    }

    #[test]
    fn tells_the_settings_of_security() {
        for name in [
            "enable_external_access",
            "Allowed_Directories",
            "secret_directory",
        ] {
            assert!(is_security_setting(name), "{name}");
        }
        for name in ["threads", "TimeZone", "memory_limit"] {
            assert!(!is_security_setting(name), "{name}");
        }
    }

    #[test]
    fn lists_are_sorted_and_distinct() {
        for list in [
            &READ_PRAGMAS[..],
            &SETTING_PRAGMAS[..],
            &EXTENSION_PRAGMAS[..],
        ] {
            assert!(list.windows(2).all(|pair| pair[0] < pair[1]), "{list:?}");
        }
    }
}
