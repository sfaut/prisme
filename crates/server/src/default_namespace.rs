//! Default database and schema of an editor, as the internal database keeps
//! them: two columns, `database_name` and `schema_name`, each empty when the
//! engine lacks the level (`docs/roadmaps/NOTEBOOK.md`, decision 4). The
//! connectors and the page know a path of names (`Namespace`), whose levels
//! are those of the engine: this module goes from one to the other.

use prisme_connectors::api::{Engine, Namespace, NamespaceLevel};
use prisme_connectors::drivers;

/// Longest name of a level, in characters, as the columns check it.
const NAME_MAX_LENGTH: usize = 255;

/// Default database and schema of an editor, empty for the levels its engine
/// lacks, and both empty for the namespace of the connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DefaultNamespace {
    /// Database, or catalog of DuckDB.
    pub database_name: String,
    /// Schema.
    pub schema_name: String,
}

impl DefaultNamespace {
    /// Names of the path `namespace`, each one at its level in `engine`. A
    /// name too long for the columns leaves both empty: a part of the path
    /// would open another namespace.
    pub(crate) fn of(namespace: &Namespace, engine: Engine) -> Self {
        let mut kept = Self::default();
        let levels = drivers::of(engine).capabilities().namespace_levels;
        for (level, name) in levels.into_iter().zip(&namespace.0) {
            if name.chars().count() > NAME_MAX_LENGTH {
                return Self::default();
            }
            match level {
                NamespaceLevel::Database | NamespaceLevel::Catalog => {
                    kept.database_name.clone_from(name);
                }
                NamespaceLevel::Schema => kept.schema_name.clone_from(name),
            }
        }
        kept
    }

    /// Path of the names, from the outermost level to the innermost one.
    pub(crate) fn into_namespace(self) -> Namespace {
        Namespace(
            [self.database_name, self.schema_name]
                .into_iter()
                .filter(|name| !name.is_empty())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_each_name_at_its_level_and_reads_the_same_path_back() {
        for (engine, path, database_name, schema_name) in [
            (Engine::Mysql, vec!["shop"], "shop", ""),
            (Engine::Clickhouse, vec!["shop"], "shop", ""),
            (
                Engine::Postgresql,
                vec!["ventes", "public"],
                "ventes",
                "public",
            ),
            (Engine::Duckdb, vec!["memory", "main"], "memory", "main"),
            (Engine::Sqlite, vec!["main"], "", "main"),
            (Engine::Mysql, vec![], "", ""),
        ] {
            let path = Namespace(path.into_iter().map(str::to_string).collect());
            let kept = DefaultNamespace::of(&path, engine);
            assert_eq!(
                (kept.database_name.as_str(), kept.schema_name.as_str()),
                (database_name, schema_name),
                "{engine:?}"
            );
            assert_eq!(kept.into_namespace(), path, "{engine:?}");
        }
    }

    #[test]
    fn keeps_nothing_of_a_path_whose_name_is_too_long() {
        let path = Namespace(vec!["ventes".to_string(), "é".repeat(256)]);
        assert_eq!(
            DefaultNamespace::of(&path, Engine::Postgresql),
            DefaultNamespace::default()
        );
    }
}
