//! Catalog of a source, whatever the engine: its namespaces (see
//! `api::Namespace`), the objects of each one, and the details of their
//! tables. The object navigator shows them; each connector reads them from
//! its source (`mysql::catalog` for MySQL and MariaDB), and gathers the
//! details of its tables, read row by row, with a `TableDetailsBuilder`.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

use crate::api::Namespace;

/// Namespace of a source, as the catalog lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NamespaceInfo {
    /// Path of the namespace.
    pub namespace: Namespace,
    /// Is it provided by the source itself (`information_schema`, `mysql`,
    /// `performance_schema`, `sys` for MySQL)? The navigator reads it last,
    /// and shows it only when the connection asks for it.
    pub system: bool,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Object of a namespace: table, view, routine, event... Or an object of
/// the server, or of a database, for an engine that has some
/// (`Capabilities::object_depths`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ObjectInfo {
    /// Name of the object.
    pub name: String,
    /// Kind of the object.
    pub kind: ObjectKind,
    /// Sort of the object within its kind, when its engine tells it (the
    /// sort of a type).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subkind: Option<ObjectSubkind>,
    /// Object of the same namespace it belongs to, shown under it: the
    /// partitioned table of a partition. `None` for an object at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<String>,
    /// Extension that created the object, so that the navigator can set
    /// the objects of the extensions apart from those of the user. `None`
    /// for an object of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub extension: Option<String>,
    /// Row count estimated by the source, for a table; `None` for another
    /// object, or a table without statistics.
    pub rows: Option<u64>,
    /// Is a scheduled object running on its schedule (`ENABLED` event), or
    /// paused? `None` for an object without a schedule.
    pub enabled: Option<bool>,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Kind of an object of a namespace, or of the server or of a database for
/// an engine that defines objects there (`Capabilities::object_depths`).
/// Kinds are only added, as the engines come (materialized view, sequence,
/// macro...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    /// Data table.
    Table,
    /// View.
    View,
    /// Table or view provided by the source itself (`information_schema`...).
    SystemTable,
    /// Stored procedure (`CALL`).
    Procedure,
    /// Stored function (called in an expression).
    Function,
    /// Scheduled event (`CREATE EVENT`).
    Event,
    /// Sequence of numbers (`CREATE SEQUENCE`, read by `nextval`).
    Sequence,
    /// Macro of an expression (`CREATE MACRO`), all its overloads under
    /// one name.
    Macro,
    /// Macro of a table (`CREATE MACRO ... AS TABLE`), read in a `FROM`.
    TableMacro,
    /// Type of the user (`CREATE TYPE`).
    Type,
    /// Database of a server, an object of the server (PostgreSQL).
    Database,
    /// Role of a server, an account or a group (`CREATE ROLE`).
    Role,
    /// Place of the files of a server (`CREATE TABLESPACE`).
    Tablespace,
    /// Extension created in a database (`CREATE EXTENSION`).
    Extension,
    /// Trigger of a database on its statements of definition (`CREATE EVENT
    /// TRIGGER`).
    EventTrigger,
    /// Tables a database publishes for its replication (`CREATE
    /// PUBLICATION`).
    Publication,
    /// Replication of the publication of another server (`CREATE
    /// SUBSCRIPTION`).
    Subscription,
    /// Access to a kind of foreign source (`CREATE FOREIGN DATA WRAPPER`).
    ForeignDataWrapper,
    /// Foreign source reached by a wrapper (`CREATE SERVER`).
    ForeignServer,
    /// Account of a role on a foreign server, under it (`CREATE USER
    /// MAPPING`).
    UserMapping,
    /// Language of the routines (`CREATE LANGUAGE`).
    Language,
    /// Conversion of a type into another (`CREATE CAST`), named `source AS
    /// target`.
    Cast,
    /// Table whose rows are in its partitions (`PARTITION BY`), each shown
    /// under it.
    PartitionedTable,
    /// View whose rows are stored, refreshed on demand (`CREATE
    /// MATERIALIZED VIEW`).
    MaterializedView,
    /// Table of a foreign server (`CREATE FOREIGN TABLE`).
    ForeignTable,
    /// Aggregate function (`CREATE AGGREGATE`), called over the rows of a
    /// group.
    Aggregate,
    /// Window function, called over the rows of a window only.
    WindowFunction,
    /// Collation (`CREATE COLLATION`).
    Collation,
    /// Operator (`CREATE OPERATOR`), all its signatures under one name.
    Operator,
    /// Class of the operators of an index method (`CREATE OPERATOR CLASS`).
    OperatorClass,
    /// Family of classes of operators (`CREATE OPERATOR FAMILY`).
    OperatorFamily,
    /// Statistics on several columns (`CREATE STATISTICS`).
    Statistics,
    /// Configuration of the text search (`CREATE TEXT SEARCH
    /// CONFIGURATION`).
    TextSearchConfiguration,
    /// Dictionary of the text search.
    TextSearchDictionary,
    /// Parser of the text search.
    TextSearchParser,
    /// Template of the dictionaries of the text search.
    TextSearchTemplate,
    /// Conversion between two encodings (`CREATE CONVERSION`).
    Conversion,
    /// Table of keys and values held in memory, read by functions or as a
    /// table (`CREATE DICTIONARY` of ClickHouse).
    Dictionary,
}

/// Sort of an object within its kind. Sorts are only added, as the engines
/// come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ObjectSubkind {
    /// Type of a closed list of labels (`CREATE TYPE ... AS ENUM`).
    Enumeration,
    /// Type of a row of named fields (`CREATE TYPE ... AS (...)`).
    Composite,
    /// Type of another type with constraints (`CREATE DOMAIN`).
    Domain,
    /// Type of ranges of another type, and of their sets (`CREATE TYPE ...
    /// AS RANGE`, and its multirange).
    Range,
    /// Type written in a language of the server (`CREATE TYPE ...
    /// (INPUT = ...)`).
    Base,
}

/// Column of a table. The fields an engine does not tell keep their default
/// value, and those that only some engines have are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ColumnInfo {
    /// Name of the column.
    pub name: String,
    /// Full type, as declared (`varchar(50)`, `int unsigned`...).
    pub column_type: String,
    /// Does the column accept NULL?
    pub nullable: bool,
    /// Role in the indexes: `PRI`, `UNI`, `MUL`, or empty string.
    pub key: String,
    /// Value assigned automatically on insert (`AUTO_INCREMENT`)?
    pub auto_increment: bool,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
    /// Expression that gives its value, for an engine that tells it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expression: Option<ColumnExpression>,
    /// Compression of its values, as the engine writes it
    /// (`CODEC(Delta(8), ZSTD(1))`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub codec: Option<String>,
    /// When its values expire, as the engine writes it
    /// (`created_at + toIntervalDay(30)`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ttl: Option<String>,
}

/// Expression that gives the value of a column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ColumnExpression {
    /// When the expression is computed.
    pub kind: ColumnExpressionKind,
    /// Expression, as the engine writes it; empty for a column without one
    /// (`EPHEMERAL` alone).
    pub text: String,
}

/// When the expression of a column is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ColumnExpressionKind {
    /// On an insert that gives no value (`DEFAULT`).
    Default,
    /// On every insert, which cannot give a value; stored (`MATERIALIZED`).
    Materialized,
    /// On every reading; not stored (`ALIAS`).
    Alias,
    /// On an insert that gives no value; not stored, read only by the
    /// expressions of the other columns (`EPHEMERAL`).
    Ephemeral,
}

/// Index of a table. The fields an engine does not tell keep their
/// default value, and are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct IndexInfo {
    /// Name of the index (`PRIMARY` for the primary key).
    pub name: String,
    /// Indexed columns, in the order of the index. A computed part appears
    /// as its expression in parentheses when the engine gives it
    /// (`(lower(name))`), as `(expression)` otherwise (MySQL functional
    /// index).
    pub columns: Vec<String>,
    /// Unique index?
    pub unique: bool,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
    /// Access method, as the engine names it (`btree`, `gin`, `brin`),
    /// for an engine that has several; `None` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub method: Option<String>,
    /// Columns the index carries without searching them (`INCLUDE`), in
    /// their order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub included: Vec<String>,
    /// Condition of the rows the index holds, for a partial index, as the
    /// engine writes it (`(a > 0)`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub predicate: Option<String>,
    /// Is NULL a value like the others for this unique index, two NULLs
    /// being then a duplicate (`NULLS NOT DISTINCT`)?
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub nulls_not_distinct: bool,
    /// Does the last column of this key hold periods that must not overlap
    /// (`WITHOUT OVERLAPS`), the other columns being equal?
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub without_overlaps: bool,
    /// Blocks of rows summed up by one entry of the index, for an index that
    /// skips blocks instead of finding rows (`GRANULARITY`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub granularity: Option<u64>,
}

/// Copy of the rows of a table in another order, or already aggregated,
/// that the engine keeps with it and reads in its place (`PROJECTION`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProjectionInfo {
    /// Name of the projection.
    pub name: String,
    /// Its query, as the engine writes it.
    pub definition: String,
}

/// Foreign key of a table. The fields an engine does not tell keep their
/// default value, and are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ForeignKeyInfo {
    /// Name of the constraint.
    pub name: String,
    /// Columns of the table, in the order of the key.
    pub columns: Vec<String>,
    /// Database of the referenced table.
    pub referenced_schema: String,
    /// Referenced table.
    pub referenced_table: String,
    /// Referenced columns, in the same order as `columns`.
    pub referenced_columns: Vec<String>,
    /// When the key is checked, for an engine that can defer it to the end
    /// of the transaction (`DEFERRABLE`); `None`, after each statement.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deferral: Option<Deferral>,
    /// Does the last column of the key hold a period, contained in the
    /// periods of the referenced rows (`PERIOD`)?
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub period: bool,
}

/// When a deferrable constraint is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Deferral {
    /// After each statement, unless a transaction defers it
    /// (`DEFERRABLE INITIALLY IMMEDIATE`).
    Immediate,
    /// At the end of the transaction (`DEFERRABLE INITIALLY DEFERRED`).
    Deferred,
}

/// Constraint of a table that is neither a key nor a foreign key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ConstraintInfo {
    /// Name of the constraint.
    pub name: String,
    /// Kind of the constraint.
    pub kind: ConstraintKind,
    /// Constraint as the engine writes it (`CHECK (a > 0)`, `EXCLUDE USING
    /// gist (r WITH &&)`).
    pub definition: String,
    /// When it is checked, as `ForeignKeyInfo::deferral`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deferral: Option<Deferral>,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Kind of a constraint of `ConstraintInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    /// Condition each row meets (`CHECK`).
    Check,
    /// No two rows whose values match by the operators given (`EXCLUDE`).
    Exclusion,
}

/// Rule of a table, which rewrites the statements on it (`CREATE RULE`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RuleInfo {
    /// Name of the rule.
    pub name: String,
    /// Event it rewrites: `SELECT`, `INSERT`, `UPDATE` or `DELETE`.
    pub event: String,
    /// Rule as the engine writes it.
    pub definition: String,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Policy of the row security of a table (`CREATE POLICY`): which rows a
/// statement sees or writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PolicyInfo {
    /// Name of the policy.
    pub name: String,
    /// Statements it applies to: `ALL`, `SELECT`, `INSERT`, `UPDATE` or
    /// `DELETE`.
    pub command: String,
    /// Does it let rows through (`PERMISSIVE`, the policies of a statement
    /// joined by `OR`), rather than hold them back (`RESTRICTIVE`, joined
    /// by `AND`)?
    pub permissive: bool,
    /// Roles it applies to, `PUBLIC` for every role.
    pub roles: Vec<String>,
    /// Condition of the rows a statement sees (`USING`), as the engine
    /// writes it.
    pub using: Option<String>,
    /// Condition of the rows a statement writes (`WITH CHECK`), as the
    /// engine writes it.
    pub check: Option<String>,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Row security of a table, when it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RowSecurity {
    /// The policies apply to every role but the owner of the table
    /// (`ENABLE ROW LEVEL SECURITY`).
    Enabled,
    /// The policies apply to the owner too (`FORCE ROW LEVEL SECURITY`).
    Forced,
}

/// Trigger of a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TriggerInfo {
    /// Name of the trigger.
    pub name: String,
    /// Timing: `BEFORE` or `AFTER`.
    pub timing: String,
    /// Event: `INSERT`, `UPDATE` or `DELETE`.
    pub event: String,
    /// Comment the source keeps for it, empty if none
    /// (`docs/guides/DEVELOPER.md`, section "Comments of the objects").
    pub comment: String,
}

/// Details of a table: columns, indexes, foreign keys and triggers, and for
/// an engine that has them, its other constraints, its rules, its row
/// security and its partitioning. What an engine does not have stays empty,
/// and is not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TableDetails {
    /// Name of the table.
    pub table: String,
    /// Columns, in declaration order.
    pub columns: Vec<ColumnInfo>,
    /// Indexes, the primary key first, then by name.
    pub indexes: Vec<IndexInfo>,
    /// Foreign keys, by name.
    pub foreign_keys: Vec<ForeignKeyInfo>,
    /// Triggers, by timing, event and execution order.
    pub triggers: Vec<TriggerInfo>,
    /// Constraints that are neither keys nor foreign keys (`CHECK`,
    /// `EXCLUDE`), by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ConstraintInfo>>", optional)]
    pub constraints: Vec<ConstraintInfo>,
    /// Rules, by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RuleInfo>>", optional)]
    pub rules: Vec<RuleInfo>,
    /// Row security, `None` when it is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub row_security: Option<RowSecurity>,
    /// Policies of the row security, by name; they may exist while it is
    /// off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PolicyInfo>>", optional)]
    pub policies: Vec<PolicyInfo>,
    /// How a partitioned table spreads its rows into its partitions, as the
    /// engine writes it (`RANGE (sold_on)`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub partition_key: Option<String>,
    /// Rows a partition holds, as the engine writes its bound (`FOR VALUES
    /// FROM ('2026-01-01') TO ('2027-01-01')`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub partition_bound: Option<String>,
    /// Storage of the table, as the engine writes it (`ReplacingMergeTree(v)`),
    /// for an engine where it decides what the table does with its rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub storage: Option<String>,
    /// Order in which the rows are stored, as the engine writes it (`ORDER BY`
    /// of a table).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sorting_key: Option<String>,
    /// Beginning of `sorting_key` held in memory to find the rows: a primary
    /// key that may repeat, which no index of `indexes` shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sparse_primary_key: Option<String>,
    /// When its rows expire, as the engine writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ttl: Option<String>,
    /// Projections, by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ProjectionInfo>>", optional)]
    pub projections: Vec<ProjectionInfo>,
}

/// Name of the index `PRIMARY`, that of the primary key.
pub const PRIMARY: &str = "PRIMARY";

/// Details of the tables of a namespace, gathered from the rows of the
/// catalog of a source: a row per column, per part of an index or of a
/// foreign key, per trigger. The parts of an index or of a key come in
/// their order, those of one index or key one after the other.
#[derive(Debug, Default)]
pub struct TableDetailsBuilder {
    /// Details of each table, by name.
    tables: BTreeMap<String, TableDetails>,
}

impl TableDetailsBuilder {
    /// Details of the table `name`, created empty if they do not exist yet.
    pub fn table(&mut self, name: &str) -> &mut TableDetails {
        self.tables
            .entry(name.to_string())
            .or_insert_with(|| TableDetails {
                table: name.to_string(),
                ..TableDetails::default()
            })
    }

    /// Adds a column to the table `table`.
    pub fn column(&mut self, table: &str, column: ColumnInfo) {
        self.table(table).columns.push(column);
    }

    /// Adds a part of an index of the table `table`: its column joins the
    /// index of the same name read just before, else starts it.
    pub fn index_part(&mut self, table: &str, part: IndexInfo) {
        let indexes = &mut self.table(table).indexes;
        match indexes.last_mut() {
            Some(last) if last.name == part.name => last.columns.extend(part.columns),
            _ => indexes.push(part),
        }
    }

    /// Adds a part of a foreign key of the table `table`: its columns join
    /// the key of the same name read just before, else start it.
    pub fn foreign_key_part(&mut self, table: &str, part: ForeignKeyInfo) {
        let keys = &mut self.table(table).foreign_keys;
        match keys.last_mut() {
            Some(last) if last.name == part.name => {
                last.columns.extend(part.columns);
                last.referenced_columns.extend(part.referenced_columns);
            }
            _ => keys.push(part),
        }
    }

    /// Adds a trigger to the table `table`.
    pub fn trigger(&mut self, table: &str, trigger: TriggerInfo) {
        self.table(table).triggers.push(trigger);
    }

    /// Details of the tables, by name, the index `PRIMARY` first of each.
    pub fn build(self) -> Vec<TableDetails> {
        let mut tables: Vec<TableDetails> = self.tables.into_values().collect();
        for details in &mut tables {
            // The sort is stable: the other indexes keep their order.
            details.indexes.sort_by_key(|index| index.name != PRIMARY);
        }
        tables
    }
}

/// Column of a part of an index: `(expression)` for a computed part (a
/// functional index of MySQL, an index on an expression of SQLite).
pub fn indexed_column(column: Option<String>) -> String {
    column.unwrap_or_else(|| "(expression)".to_string())
}

/// Marks the keys of the columns as MySQL does, for the engines that do not
/// tell them: `PRI` every column of the primary key (the index `PRIMARY`),
/// then, for the other columns that come first in an index, `UNI` for a
/// unique index of one column, `MUL` otherwise.
pub fn mark_index_keys(details: &mut TableDetails) {
    let primary = details.indexes.iter().filter(|index| index.name == PRIMARY);
    for name in primary.flat_map(|index| &index.columns) {
        if let Some(column) = details
            .columns
            .iter_mut()
            .find(|column| column.name == *name)
        {
            column.key = "PRI".to_string();
        }
    }
    for index in &details.indexes {
        let Some(first) = index.columns.first() else {
            continue;
        };
        let key = if index.unique && index.columns.len() == 1 {
            "UNI"
        } else {
            "MUL"
        };
        if let Some(column) = details
            .columns
            .iter_mut()
            .find(|column| column.name == *first && column.key.is_empty())
        {
            column.key = key.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(name: &str, column: &str, unique: bool) -> IndexInfo {
        IndexInfo {
            name: name.to_string(),
            columns: vec![column.to_string()],
            unique,
            comment: String::new(),
            ..IndexInfo::default()
        }
    }

    fn column(name: &str) -> ColumnInfo {
        ColumnInfo {
            name: name.to_string(),
            column_type: "INTEGER".to_string(),
            nullable: true,
            ..ColumnInfo::default()
        }
    }

    #[test]
    fn gathers_the_parts_of_the_indexes_and_of_the_keys() {
        let mut builder = TableDetailsBuilder::default();
        builder.column("t", column("a"));
        builder.column("t", column("b"));
        builder.index_part("t", index("by_ab", "a", false));
        builder.index_part("t", index("by_ab", "b", false));
        builder.index_part("t", index(PRIMARY, "a", true));
        for (column, referenced) in [("a", "x"), ("b", "y")] {
            builder.foreign_key_part(
                "t",
                ForeignKeyInfo {
                    name: "fk".to_string(),
                    columns: vec![column.to_string()],
                    referenced_schema: "s".to_string(),
                    referenced_table: "u".to_string(),
                    referenced_columns: vec![referenced.to_string()],
                    ..ForeignKeyInfo::default()
                },
            );
        }
        builder.table("empty");
        let tables = builder.build();
        assert_eq!(tables.len(), 2);
        let t = &tables[1];
        let indexes: Vec<(&str, Vec<&str>)> = t
            .indexes
            .iter()
            .map(|index| {
                let columns = index.columns.iter().map(String::as_str).collect();
                (index.name.as_str(), columns)
            })
            .collect();
        assert_eq!(indexes, [(PRIMARY, vec!["a"]), ("by_ab", vec!["a", "b"])]);
        assert_eq!(t.foreign_keys[0].columns, ["a", "b"]);
        assert_eq!(t.foreign_keys[0].referenced_columns, ["x", "y"]);
    }

    #[test]
    fn sends_only_the_details_an_engine_tells() {
        let details = TableDetails {
            table: "t".to_string(),
            indexes: vec![index(PRIMARY, "a", true)],
            foreign_keys: vec![ForeignKeyInfo {
                name: "fk".to_string(),
                ..ForeignKeyInfo::default()
            }],
            ..TableDetails::default()
        };
        let sent = serde_json::to_value(&details).unwrap();
        let fields = |value: &serde_json::Value| -> Vec<String> {
            value.as_object().unwrap().keys().cloned().collect()
        };
        assert_eq!(
            fields(&sent),
            ["columns", "foreign_keys", "indexes", "table", "triggers"]
        );
        assert_eq!(
            fields(&sent["indexes"][0]),
            ["columns", "comment", "name", "unique"]
        );
        assert_eq!(
            fields(&sent["foreign_keys"][0]),
            [
                "columns",
                "name",
                "referenced_columns",
                "referenced_schema",
                "referenced_table"
            ]
        );
    }

    #[test]
    fn marks_the_first_column_of_each_index() {
        let mut details = TableDetails {
            table: "t".to_string(),
            columns: vec![
                column("a"),
                column("b"),
                column("c"),
                column("d"),
                column("e"),
            ],
            indexes: vec![
                index(PRIMARY, "d", true),
                index("u", "a", true),
                index("m", "b", false),
                index("on_d", "d", false),
            ],
            ..TableDetails::default()
        };
        details.indexes[0].columns.push("e".to_string());
        details.indexes[2].columns.push("c".to_string());
        mark_index_keys(&mut details);
        let keys: Vec<&str> = details.columns.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["UNI", "MUL", "", "PRI", "PRI"]);
    }
}
