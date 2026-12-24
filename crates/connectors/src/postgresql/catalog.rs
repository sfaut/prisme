//! Catalog of a PostgreSQL server, read in `pg_catalog`, in the neutral
//! form of `crate::catalog` (`docs/roadmaps/POSTGRESQL.md`, decisions 18,
//! 19, 39 and 40): one query per level and part, valid from 12, the
//! columns of a later version read on that version only, and every
//! `"char"` cast to `text` (from 15, `name || "char"` is ambiguous).
//!
//! The namespaces are the schemas of the database of the session, its
//! first level. The objects are read at their level: those of the server
//! (databases, roles, tablespaces) for the empty namespace, those of the
//! database for its namespace of one level, those of a schema for its
//! namespace of two; each object an extension made is marked by its name
//! (`pg_depend`, `deptype = 'e'`). A partition is shown under its
//! partitioned table, when both are in the same schema.
//!
//! As for the other engines, the primary key is the index `PRIMARY`, and
//! the keys of the columns are marked as MySQL marks them
//! (`catalog::mark_index_keys`). A `NOT NULL` constraint of 18 is the
//! nullability of its column, not a constraint of its own.

use futures_util::future::BoxFuture;

use super::driver::rows;
use super::wire::Wire;
use crate::api::{CatalogReader, ConnectorError, Namespace};
use crate::catalog::{
    ColumnInfo, ConstraintInfo, ConstraintKind, Deferral, ForeignKeyInfo, IndexInfo, NamespaceInfo,
    ObjectInfo, ObjectKind, ObjectSubkind, PRIMARY, PolicyInfo, RowSecurity, RuleInfo,
    TableDetails, TableDetailsBuilder, TriggerInfo, mark_index_keys,
};
use crate::quoting::literal;

/// Reader of the catalog through the connection of a session.
pub(super) struct PostgresqlCatalog<'a> {
    /// Connection of the session, borrowed for the reading.
    wire: &'a mut Wire,
    /// Major version of the server (`12` to `19`).
    major: u32,
}

impl<'a> PostgresqlCatalog<'a> {
    /// Reader on `wire`, to a server of major version `major`.
    pub(super) fn new(wire: &'a mut Wire, major: u32) -> Self {
        Self { wire, major }
    }

    /// Rows of the query `sql`, traced.
    async fn rows(&mut self, sql: &str) -> Result<Vec<Row>, ConnectorError> {
        Ok(rows(self.wire, sql).await?.into_iter().map(Row).collect())
    }

    /// Fails unless `database` is the database of the session: another
    /// one is read by a session of its own (`docs/roadmaps/POSTGRESQL.md`,
    /// decision 9).
    async fn check_database(&mut self, database: &str) -> Result<(), ConnectorError> {
        let current = self.rows("SELECT current_database()").await?;
        match current.first() {
            Some(row) if row.text(0) == database => Ok(()),
            _ => Err(ConnectorError::Unsupported(
                "the catalog of another database than that of the session",
            )),
        }
    }
}

/// A row of a query of the catalog, each value as text.
struct Row(Vec<Option<String>>);

impl Row {
    /// Value of column `index`, empty for `NULL`.
    fn text(&self, index: usize) -> String {
        self.optional(index).unwrap_or_default()
    }

    /// Value of column `index`, `None` for `NULL`.
    fn optional(&self, index: usize) -> Option<String> {
        self.0.get(index).cloned().flatten()
    }

    /// Boolean of column `index` (`t`).
    fn flag(&self, index: usize) -> bool {
        self.0
            .get(index)
            .is_some_and(|value| value.as_deref() == Some("t"))
    }

    /// Texts of the JSON array of column `index`, empty for `NULL`.
    fn list(&self, index: usize) -> Vec<String> {
        self.optional(index)
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }
}

/// Name of the extension that made the object `id` of the catalog
/// `catalog`, `NULL` for an object of the user.
fn extension(catalog: &str, id: &str) -> String {
    format!(
        "(SELECT e.extname FROM pg_depend d JOIN pg_extension e ON e.oid = d.refobjid \
         WHERE d.classid = '{catalog}'::regclass AND d.objid = {id} AND d.deptype = 'e' LIMIT 1)"
    )
}

/// Comment of the object `id` of the catalog `catalog`, empty if none.
fn comment(catalog: &str, id: &str) -> String {
    format!("coalesce(obj_description({id}, '{catalog}'), '')")
}

/// Comment of the object `id` of the shared catalog `catalog`, empty if
/// none.
fn shared_comment(catalog: &str, id: &str) -> String {
    format!("coalesce(shobj_description({id}, '{catalog}'), '')")
}

/// Objects of the server: databases (not the templates, nor those that
/// refuse connections), roles (not those of the system, `pg_*`),
/// tablespaces. Columns: name, kind, comment.
fn server_objects() -> String {
    format!(
        "SELECT datname, 'database', {} FROM pg_database WHERE NOT datistemplate AND datallowconn \
         UNION ALL SELECT rolname, 'role', {} FROM pg_roles WHERE rolname !~ '^pg_' \
         UNION ALL SELECT spcname, 'tablespace', {} FROM pg_tablespace \
         ORDER BY 2, 1",
        shared_comment("pg_database", "oid"),
        shared_comment("pg_authid", "oid"),
        shared_comment("pg_tablespace", "oid"),
    )
}

/// Objects of the database of the session: extensions, event triggers,
/// publications, subscriptions, foreign-data wrappers, foreign servers and
/// their user mappings (under them, without their options), procedural
/// languages, casts of the user. Columns: name, kind, parent, extension,
/// enabled, comment.
fn database_objects() -> String {
    format!(
        "SELECT extname, 'extension', NULL, NULL, NULL, {extension_comment} FROM pg_extension \
         UNION ALL SELECT evtname, 'event_trigger', NULL, {event_extension}, (evtenabled <> 'D')::text, {event_comment} FROM pg_event_trigger \
         UNION ALL SELECT pubname, 'publication', NULL, NULL, NULL, {publication_comment} FROM pg_publication \
         UNION ALL SELECT subname, 'subscription', NULL, NULL, subenabled::text, {subscription_comment} FROM pg_subscription \
           WHERE subdbid = (SELECT oid FROM pg_database WHERE datname = current_database()) \
         UNION ALL SELECT fdwname, 'foreign_data_wrapper', NULL, {wrapper_extension}, NULL, {wrapper_comment} FROM pg_foreign_data_wrapper \
         UNION ALL SELECT srvname, 'foreign_server', NULL, {server_extension}, NULL, {server_comment} FROM pg_foreign_server \
         UNION ALL SELECT usename, 'user_mapping', srvname, NULL, NULL, '' FROM pg_user_mappings \
         UNION ALL SELECT lanname, 'language', NULL, {language_extension}, NULL, {language_comment} FROM pg_language WHERE lanispl \
         UNION ALL SELECT format_type(castsource, NULL) || ' AS ' || format_type(casttarget, NULL), 'cast', NULL, \
           {cast_extension}, NULL, {cast_comment} FROM pg_cast WHERE oid >= 16384 \
         ORDER BY 2, 3, 1",
        extension_comment = comment("pg_extension", "oid"),
        event_extension = extension("pg_event_trigger", "oid"),
        event_comment = comment("pg_event_trigger", "oid"),
        publication_comment = comment("pg_publication", "oid"),
        subscription_comment = shared_comment("pg_subscription", "oid"),
        wrapper_extension = extension("pg_foreign_data_wrapper", "oid"),
        wrapper_comment = comment("pg_foreign_data_wrapper", "oid"),
        server_extension = extension("pg_foreign_server", "oid"),
        server_comment = comment("pg_foreign_server", "oid"),
        language_extension = extension("pg_language", "oid"),
        language_comment = comment("pg_language", "oid"),
        cast_extension = extension("pg_cast", "oid"),
        cast_comment = comment("pg_cast", "oid"),
    )
}

/// OID of the schema `name`, as a subquery: a cast to `regnamespace`
/// would read the name as SQL, folding its case.
fn schema_oid(name: &str) -> String {
    format!(
        "(SELECT oid FROM pg_namespace WHERE nspname = {})",
        literal(name)
    )
}

/// Objects of the schema `schema` named in a catalog whose columns are
/// `name`, `namespace` and `oid`: one row per name, those of several
/// signatures (operators, classes of several methods) once.
fn named(catalog: &str, name: &str, namespace: &str, kind: &str, schema: &str) -> String {
    format!(
        "SELECT {name}, '{kind}', NULL, NULL, min({extension}), NULL, min({comment}) \
         FROM {catalog} WHERE {namespace} = {schema} GROUP BY {name}",
        extension = extension(catalog, "oid"),
        comment = comment(catalog, "oid"),
    )
}

/// Objects of the schema `schema`: relations, routines, types and the other
/// objects of a schema. Columns: name, kind, subkind, parent, extension,
/// estimated rows, comment. The rows of a table never analyzed are
/// unknown: `reltuples` is `-1` from 14, and `0` before, which an empty
/// table gives too.
fn schema_objects(schema: &str, major: u32) -> String {
    let schema = schema_oid(schema);
    let unknown_rows = if major >= 14 { "-1" } else { "0" };
    let relations = format!(
        "SELECT c.relname, CASE c.relkind::text WHEN 'r' THEN 'table' WHEN 'p' THEN 'partitioned_table' \
           WHEN 'v' THEN 'view' WHEN 'm' THEN 'materialized_view' WHEN 'f' THEN 'foreign_table' \
           ELSE 'sequence' END, NULL, \
           (SELECT p.relname FROM pg_inherits i JOIN pg_class p ON p.oid = i.inhparent \
             WHERE i.inhrelid = c.oid AND c.relispartition AND p.relnamespace = c.relnamespace LIMIT 1), \
           {extension}, \
           CASE WHEN c.relkind IN ('r', 'm') AND c.reltuples <> {unknown_rows} THEN c.reltuples::bigint::text END, \
           {comment} \
         FROM pg_class c WHERE c.relnamespace = {schema} \
           AND c.relkind IN ('r', 'p', 'v', 'm', 'f', 'S')",
        extension = extension("pg_class", "c.oid"),
        comment = comment("pg_class", "c.oid"),
    );
    let routines = format!(
        "SELECT p.proname, CASE p.prokind::text WHEN 'p' THEN 'procedure' WHEN 'a' THEN 'aggregate' \
           WHEN 'w' THEN 'window_function' ELSE 'function' END, NULL, NULL, min({extension}), NULL, \
           min({comment}) \
         FROM pg_proc p WHERE p.pronamespace = {schema} GROUP BY p.proname, p.prokind",
        extension = extension("pg_proc", "p.oid"),
        comment = comment("pg_proc", "p.oid"),
    );
    // The row types of the relations, and the arrays, are not types of
    // their own.
    let types = format!(
        "SELECT t.typname, 'type', CASE t.typtype::text WHEN 'e' THEN 'enumeration' \
           WHEN 'c' THEN 'composite' WHEN 'd' THEN 'domain' WHEN 'b' THEN 'base' ELSE 'range' END, \
           NULL, {extension}, NULL, {comment} \
         FROM pg_type t WHERE t.typnamespace = {schema} \
           AND t.typtype IN ('b', 'c', 'd', 'e', 'r', 'm') AND t.typcategory <> 'A' \
           AND (t.typtype <> 'c' OR (SELECT r.relkind FROM pg_class r WHERE r.oid = t.typrelid) = 'c')",
        extension = extension("pg_type", "t.oid"),
        comment = comment("pg_type", "t.oid"),
    );
    let others = [
        ("pg_collation", "collname", "collnamespace", "collation"),
        ("pg_operator", "oprname", "oprnamespace", "operator"),
        ("pg_opclass", "opcname", "opcnamespace", "operator_class"),
        ("pg_opfamily", "opfname", "opfnamespace", "operator_family"),
        ("pg_statistic_ext", "stxname", "stxnamespace", "statistics"),
        (
            "pg_ts_config",
            "cfgname",
            "cfgnamespace",
            "text_search_configuration",
        ),
        (
            "pg_ts_dict",
            "dictname",
            "dictnamespace",
            "text_search_dictionary",
        ),
        (
            "pg_ts_parser",
            "prsname",
            "prsnamespace",
            "text_search_parser",
        ),
        (
            "pg_ts_template",
            "tmplname",
            "tmplnamespace",
            "text_search_template",
        ),
        ("pg_conversion", "conname", "connamespace", "conversion"),
    ]
    .map(|(catalog, name, namespace, kind)| named(catalog, name, namespace, kind, &schema));
    [relations, routines, types]
        .into_iter()
        .chain(others)
        .collect::<Vec<_>>()
        .join(" UNION ALL ")
        + " ORDER BY 2, 1"
}

/// Kind of the key `key` of the queries of the objects.
fn kind_of(key: &str) -> Option<ObjectKind> {
    Some(match key {
        "database" => ObjectKind::Database,
        "role" => ObjectKind::Role,
        "tablespace" => ObjectKind::Tablespace,
        "extension" => ObjectKind::Extension,
        "event_trigger" => ObjectKind::EventTrigger,
        "publication" => ObjectKind::Publication,
        "subscription" => ObjectKind::Subscription,
        "foreign_data_wrapper" => ObjectKind::ForeignDataWrapper,
        "foreign_server" => ObjectKind::ForeignServer,
        "user_mapping" => ObjectKind::UserMapping,
        "language" => ObjectKind::Language,
        "cast" => ObjectKind::Cast,
        "table" => ObjectKind::Table,
        "partitioned_table" => ObjectKind::PartitionedTable,
        "view" => ObjectKind::View,
        "materialized_view" => ObjectKind::MaterializedView,
        "foreign_table" => ObjectKind::ForeignTable,
        "sequence" => ObjectKind::Sequence,
        "function" => ObjectKind::Function,
        "procedure" => ObjectKind::Procedure,
        "aggregate" => ObjectKind::Aggregate,
        "window_function" => ObjectKind::WindowFunction,
        "type" => ObjectKind::Type,
        "collation" => ObjectKind::Collation,
        "operator" => ObjectKind::Operator,
        "operator_class" => ObjectKind::OperatorClass,
        "operator_family" => ObjectKind::OperatorFamily,
        "statistics" => ObjectKind::Statistics,
        "text_search_configuration" => ObjectKind::TextSearchConfiguration,
        "text_search_dictionary" => ObjectKind::TextSearchDictionary,
        "text_search_parser" => ObjectKind::TextSearchParser,
        "text_search_template" => ObjectKind::TextSearchTemplate,
        "conversion" => ObjectKind::Conversion,
        _ => return None,
    })
}

/// Sort of a type of the key `key` of the query of the objects of a schema.
fn subkind_of(key: &str) -> Option<ObjectSubkind> {
    Some(match key {
        "enumeration" => ObjectSubkind::Enumeration,
        "composite" => ObjectSubkind::Composite,
        "domain" => ObjectSubkind::Domain,
        "range" => ObjectSubkind::Range,
        "base" => ObjectSubkind::Base,
        _ => return None,
    })
}

/// An object of a namespace, without what its level does not tell.
fn object(name: String, kind: ObjectKind, comment: String) -> ObjectInfo {
    ObjectInfo {
        name,
        kind,
        subkind: None,
        parent: None,
        extension: None,
        rows: None,
        enabled: None,
        comment,
    }
}

/// Schemas of the database of the session, those of the system marked.
const SCHEMAS_QUERY: &str = "SELECT current_database(), nspname, \
     nspname IN ('pg_catalog', 'information_schema') OR nspname LIKE 'pg\\_toast%' \
       OR nspname LIKE 'pg\\_temp\\_%', \
     coalesce(obj_description(oid, 'pg_namespace'), '') \
     FROM pg_namespace ORDER BY nspname";

impl CatalogReader for PostgresqlCatalog<'_> {
    fn namespaces(&mut self) -> BoxFuture<'_, Result<Vec<NamespaceInfo>, ConnectorError>> {
        Box::pin(async move {
            let rows = self.rows(SCHEMAS_QUERY).await?;
            Ok(rows
                .into_iter()
                .map(|row| NamespaceInfo {
                    namespace: Namespace(vec![row.text(0), row.text(1)]),
                    system: row.flag(2),
                    comment: row.text(3),
                })
                .collect())
        })
    }

    fn objects<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<ObjectInfo>, ConnectorError>> {
        Box::pin(async move {
            match namespace.0.as_slice() {
                [] => {
                    let rows = self.rows(&server_objects()).await?;
                    Ok(rows
                        .into_iter()
                        .filter_map(|row| {
                            let kind = kind_of(&row.text(1))?;
                            Some(object(row.text(0), kind, row.text(2)))
                        })
                        .collect())
                }
                [database] => {
                    self.check_database(database).await?;
                    let rows = self.rows(&database_objects()).await?;
                    Ok(rows
                        .into_iter()
                        .filter_map(|row| {
                            let kind = kind_of(&row.text(1))?;
                            Some(ObjectInfo {
                                parent: row.optional(2),
                                extension: row.optional(3),
                                enabled: row.optional(4).map(|enabled| enabled == "true"),
                                ..object(row.text(0), kind, row.text(5))
                            })
                        })
                        .collect())
                }
                [database, schema] => {
                    self.check_database(database).await?;
                    let rows = self.rows(&schema_objects(schema, self.major)).await?;
                    Ok(rows
                        .into_iter()
                        .filter_map(|row| {
                            let kind = kind_of(&row.text(1))?;
                            Some(ObjectInfo {
                                subkind: row.optional(2).as_deref().and_then(subkind_of),
                                parent: row.optional(3),
                                extension: row.optional(4),
                                rows: row.optional(5).and_then(|rows| rows.parse().ok()),
                                ..object(row.text(0), kind, row.text(6))
                            })
                        })
                        .collect())
                }
                _ => Err(ConnectorError::Unsupported(
                    "a namespace of more than two levels",
                )),
            }
        })
    }

    fn details<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<TableDetails>, ConnectorError>> {
        Box::pin(async move {
            let [database, schema] = namespace.0.as_slice() else {
                return Err(ConnectorError::Unsupported(
                    "the details of the tables outside a schema",
                ));
            };
            self.check_database(database).await?;
            let schema = schema_oid(schema);
            let mut builder = TableDetailsBuilder::default();
            for row in self.rows(&tables_query(&schema)).await? {
                let table = builder.table(&row.text(0));
                table.row_security = match (row.flag(1), row.flag(2)) {
                    (true, true) => Some(RowSecurity::Forced),
                    (true, false) => Some(RowSecurity::Enabled),
                    _ => None,
                };
                table.partition_key = row.optional(3);
                table.partition_bound = row.optional(4);
            }
            for row in self.rows(&columns_query(&schema)).await? {
                builder.column(
                    &row.text(0),
                    ColumnInfo {
                        name: row.text(1),
                        column_type: row.text(2),
                        nullable: row.flag(3),
                        key: String::new(),
                        auto_increment: row.flag(4),
                        comment: row.text(5),
                        ..ColumnInfo::default()
                    },
                );
            }
            for row in self.rows(&indexes_query(&schema, self.major)).await? {
                let name = if row.flag(2) {
                    PRIMARY.to_string()
                } else {
                    row.text(1)
                };
                builder.table(&row.text(0)).indexes.push(IndexInfo {
                    name,
                    columns: row.list(5),
                    unique: row.flag(3),
                    comment: row.text(10),
                    method: row.optional(4),
                    included: row.list(6),
                    predicate: row.optional(7),
                    nulls_not_distinct: row.flag(8),
                    without_overlaps: row.flag(9),
                    ..IndexInfo::default()
                });
            }
            for row in self.rows(&foreign_keys_query(&schema, self.major)).await? {
                builder
                    .table(&row.text(0))
                    .foreign_keys
                    .push(ForeignKeyInfo {
                        name: row.text(1),
                        columns: row.list(2),
                        referenced_schema: row.text(3),
                        referenced_table: row.text(4),
                        referenced_columns: row.list(5),
                        deferral: deferral(row.flag(6), row.flag(7)),
                        period: row.flag(8),
                    });
            }
            for row in self.rows(&triggers_query(&schema)).await? {
                builder.trigger(
                    &row.text(0),
                    TriggerInfo {
                        name: row.text(1),
                        timing: row.text(2),
                        event: row.text(3),
                        comment: row.text(4),
                    },
                );
            }
            for row in self.rows(&constraints_query(&schema)).await? {
                let kind = if row.text(2) == "x" {
                    ConstraintKind::Exclusion
                } else {
                    ConstraintKind::Check
                };
                builder
                    .table(&row.text(0))
                    .constraints
                    .push(ConstraintInfo {
                        name: row.text(1),
                        kind,
                        definition: row.text(3),
                        deferral: deferral(row.flag(4), row.flag(5)),
                        comment: row.text(6),
                    });
            }
            for row in self.rows(&rules_query(&schema)).await? {
                builder.table(&row.text(0)).rules.push(RuleInfo {
                    name: row.text(1),
                    event: row.text(2),
                    definition: row.text(3),
                    comment: row.text(4),
                });
            }
            for row in self.rows(&policies_query(&schema)).await? {
                builder.table(&row.text(0)).policies.push(PolicyInfo {
                    name: row.text(1),
                    command: row.text(2),
                    permissive: row.flag(3),
                    roles: row.list(4),
                    using: row.optional(5),
                    check: row.optional(6),
                    comment: row.text(7),
                });
            }
            let mut tables = builder.build();
            for table in &mut tables {
                mark_index_keys(table);
            }
            Ok(tables)
        })
    }
}

/// When a deferrable constraint is checked, from `condeferrable` and
/// `condeferred`.
fn deferral(deferrable: bool, deferred: bool) -> Option<Deferral> {
    match (deferrable, deferred) {
        (true, true) => Some(Deferral::Deferred),
        (true, false) => Some(Deferral::Immediate),
        _ => None,
    }
}

/// Relations of a schema whose details are read, with columns. Columns:
/// name, row security on, forced, key of a partitioned table, bound of a
/// partition.
const RELATIONS: &str = "c.relkind IN ('r', 'p', 'v', 'm', 'f')";

/// Relations of the schema `schema` (the subquery of its OID), with their row security
/// and their partitioning.
fn tables_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, c.relrowsecurity, c.relforcerowsecurity, \
           CASE WHEN c.relkind = 'p' THEN pg_get_partkeydef(c.oid) END, \
           CASE WHEN c.relispartition THEN pg_get_expr(c.relpartbound, c.oid) END \
         FROM pg_class c WHERE c.relnamespace = {schema} AND {RELATIONS} \
         ORDER BY c.relname"
    )
}

/// Columns of the relations of the schema `schema`, in their order: table,
/// name, type, nullable, filled by the server (identity, or a default of a
/// sequence), comment.
fn columns_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, a.attname, format_type(a.atttypid, a.atttypmod), NOT a.attnotnull, \
           a.attidentity <> '' OR coalesce(pg_get_expr(d.adbin, d.adrelid) LIKE 'nextval(%', false), \
           coalesce(col_description(c.oid, a.attnum), '') \
         FROM pg_class c JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped \
         LEFT JOIN pg_attrdef d ON d.adrelid = c.oid AND d.adnum = a.attnum \
         WHERE c.relnamespace = {schema} AND {RELATIONS} \
         ORDER BY c.relname, a.attnum"
    )
}

/// Indexes of the tables of the schema `schema`: table, name, primary,
/// unique, method, key columns (JSON, an expression in parentheses),
/// included columns (JSON), predicate, `NULLS NOT DISTINCT` (15),
/// `WITHOUT OVERLAPS` (18), comment.
fn indexes_query(schema: &str, major: u32) -> String {
    let part = |range: &str| {
        format!(
            "(SELECT json_agg(CASE WHEN i.indkey[k - 1] = 0 \
               THEN '(' || pg_get_indexdef(i.indexrelid, k, true) || ')' \
               ELSE pg_get_indexdef(i.indexrelid, k, true) END ORDER BY k) \
             FROM generate_series({range}) k)"
        )
    };
    let nulls_not_distinct = if major >= 15 {
        "i.indnullsnotdistinct"
    } else {
        "false"
    };
    let without_overlaps = if major >= 18 {
        "EXISTS (SELECT FROM pg_constraint k WHERE k.conindid = i.indexrelid AND k.conperiod)"
    } else {
        "false"
    };
    format!(
        "SELECT c.relname, x.relname, i.indisprimary, i.indisunique, m.amname, {keys}, {included}, \
           pg_get_expr(i.indpred, i.indrelid), {nulls_not_distinct}, {without_overlaps}, \
           coalesce(obj_description(i.indexrelid, 'pg_class'), '') \
         FROM pg_index i JOIN pg_class c ON c.oid = i.indrelid JOIN pg_class x ON x.oid = i.indexrelid \
         JOIN pg_am m ON m.oid = x.relam \
         WHERE c.relnamespace = {schema} \
         ORDER BY c.relname, NOT i.indisprimary, x.relname",
        keys = part("1, i.indnkeyatts"),
        included = part("i.indnkeyatts + 1, i.indnatts"),
    )
}

/// Columns of the key `key` of the relation `relation`, as a JSON array in
/// their order.
fn key_columns(key: &str, relation: &str) -> String {
    format!(
        "(SELECT json_agg(a.attname ORDER BY u.position) \
         FROM unnest(k.{key}) WITH ORDINALITY u(number, position) \
         JOIN pg_attribute a ON a.attrelid = k.{relation} AND a.attnum = u.number)"
    )
}

/// Foreign keys of the tables of the schema `schema`: table, name,
/// columns, referenced schema and table, referenced columns, deferrable,
/// deferred, `PERIOD` (18).
fn foreign_keys_query(schema: &str, major: u32) -> String {
    let period = if major >= 18 { "k.conperiod" } else { "false" };
    format!(
        "SELECT c.relname, k.conname, {columns}, rn.nspname, r.relname, {referenced}, \
           k.condeferrable, k.condeferred, {period} \
         FROM pg_constraint k JOIN pg_class c ON c.oid = k.conrelid \
         JOIN pg_class r ON r.oid = k.confrelid JOIN pg_namespace rn ON rn.oid = r.relnamespace \
         WHERE c.relnamespace = {schema} AND k.contype = 'f' \
         ORDER BY c.relname, k.conname",
        columns = key_columns("conkey", "conrelid"),
        referenced = key_columns("confkey", "confrelid"),
    )
}

/// Triggers of the tables of the schema `schema`, those of the system (of
/// the foreign keys) left out: table, name, timing, events joined by `OR`,
/// comment.
fn triggers_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, t.tgname, \
           CASE WHEN t.tgtype::int & 2 <> 0 THEN 'BEFORE' WHEN t.tgtype::int & 64 <> 0 THEN 'INSTEAD OF' \
           ELSE 'AFTER' END, \
           concat_ws(' OR ', CASE WHEN t.tgtype::int & 4 <> 0 THEN 'INSERT' END, \
             CASE WHEN t.tgtype::int & 16 <> 0 THEN 'UPDATE' END, \
             CASE WHEN t.tgtype::int & 8 <> 0 THEN 'DELETE' END, \
             CASE WHEN t.tgtype::int & 32 <> 0 THEN 'TRUNCATE' END), \
           coalesce(obj_description(t.oid, 'pg_trigger'), '') \
         FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid \
         WHERE c.relnamespace = {schema} AND NOT t.tgisinternal \
         ORDER BY c.relname, 3, 4, t.tgname"
    )
}

/// `CHECK` and `EXCLUDE` constraints of the tables of the schema `schema`:
/// table, name, kind (`c`, `x`), definition, deferrable, deferred,
/// comment.
fn constraints_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, k.conname, k.contype::text, pg_get_constraintdef(k.oid, true), \
           k.condeferrable, k.condeferred, coalesce(obj_description(k.oid, 'pg_constraint'), '') \
         FROM pg_constraint k JOIN pg_class c ON c.oid = k.conrelid \
         WHERE c.relnamespace = {schema} AND k.contype IN ('c', 'x') \
         ORDER BY c.relname, k.conname"
    )
}

/// Rules of the relations of the schema `schema`, those of the views
/// (`_RETURN`) left out: table, name, event, definition, comment.
fn rules_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, r.rulename, \
           CASE r.ev_type::text WHEN '1' THEN 'SELECT' WHEN '2' THEN 'UPDATE' WHEN '3' THEN 'INSERT' \
           ELSE 'DELETE' END, \
           pg_get_ruledef(r.oid, true), coalesce(obj_description(r.oid, 'pg_rewrite'), '') \
         FROM pg_rewrite r JOIN pg_class c ON c.oid = r.ev_class \
         WHERE c.relnamespace = {schema} AND r.rulename <> '_RETURN' \
         ORDER BY c.relname, r.rulename"
    )
}

/// Policies of the row security of the tables of the schema `schema`:
/// table, name, command, permissive, roles (JSON, `PUBLIC` for every
/// role), `USING`, `WITH CHECK`, comment.
fn policies_query(schema: &str) -> String {
    format!(
        "SELECT c.relname, p.polname, \
           CASE p.polcmd::text WHEN 'r' THEN 'SELECT' WHEN 'a' THEN 'INSERT' WHEN 'w' THEN 'UPDATE' \
           WHEN 'd' THEN 'DELETE' ELSE 'ALL' END, \
           p.polpermissive, \
           (SELECT json_agg(CASE WHEN r = 0 THEN 'PUBLIC' ELSE pg_get_userbyid(r)::text END) \
             FROM unnest(p.polroles) r), \
           pg_get_expr(p.polqual, p.polrelid), pg_get_expr(p.polwithcheck, p.polrelid), \
           coalesce(obj_description(p.oid, 'pg_policy'), '') \
         FROM pg_policy p JOIN pg_class c ON c.oid = p.polrelid \
         WHERE c.relnamespace = {schema} \
         ORDER BY c.relname, p.polname"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_every_kind_of_its_queries() {
        for key in [
            "database",
            "role",
            "tablespace",
            "extension",
            "event_trigger",
            "publication",
            "subscription",
            "foreign_data_wrapper",
            "foreign_server",
            "user_mapping",
            "language",
            "cast",
            "table",
            "partitioned_table",
            "view",
            "materialized_view",
            "foreign_table",
            "sequence",
            "function",
            "procedure",
            "aggregate",
            "window_function",
            "type",
            "collation",
            "operator",
            "operator_class",
            "operator_family",
            "statistics",
            "text_search_configuration",
            "text_search_dictionary",
            "text_search_parser",
            "text_search_template",
            "conversion",
        ] {
            let kind = kind_of(key).unwrap_or_else(|| panic!("{key}"));
            assert!(
                super::super::driver::capabilities()
                    .object_kinds
                    .contains(&kind),
                "{key}"
            );
        }
        assert_eq!(kind_of("index"), None);
        assert_eq!(subkind_of("composite"), Some(ObjectSubkind::Composite));
    }

    #[test]
    fn reads_the_columns_of_a_later_version_on_that_version_only() {
        assert!(!indexes_query("0", 14).contains("indnullsnotdistinct"));
        assert!(indexes_query("0", 15).contains("indnullsnotdistinct"));
        assert!(!foreign_keys_query("0", 17).contains("conperiod"));
        assert!(foreign_keys_query("0", 18).contains("conperiod"));
        assert!(schema_objects("s", 12).contains("c.reltuples <> 0"));
        assert!(schema_objects("s", 14).contains("c.reltuples <> -1"));
    }

    #[test]
    fn reads_the_values_of_a_row() {
        let row = Row(vec![
            Some("t".to_string()),
            None,
            Some("[\"a\", \"b\"]".to_string()),
        ]);
        assert!(row.flag(0));
        assert!(!row.flag(1));
        assert_eq!(row.text(1), "");
        assert_eq!(row.list(2), ["a", "b"]);
        assert!(row.list(1).is_empty());
        assert_eq!(deferral(true, true), Some(Deferral::Deferred));
        assert_eq!(deferral(false, false), None);
    }
}
