//! Catalog of a ClickHouse server, from its database `system`
//! (`docs/roadmaps/CLICKHOUSE.md`, decision 13): its databases, their tables,
//! views, materialized views and dictionaries, and, on the server itself,
//! the functions of the users and the accounts.
//!
//! The queries are the same from 25.3 to 26.12. An account that may not read
//! one of the lesser tables (roles, functions, indexes) gets a catalog
//! without them; the history of the queries tells the refusal.

use futures_util::future::BoxFuture;
use tokio::sync::Mutex;

use super::link::Link;
use super::server_text::{Created, engine, split, table_ttl};
use super::session::traced_rows;
use super::values::{literal, nullable};
use crate::api::{CatalogReader, ConnectorError, Namespace};
use crate::catalog::{
    ColumnExpression, ColumnExpressionKind, ColumnInfo, IndexInfo, NamespaceInfo, ObjectInfo,
    ObjectKind, ProjectionInfo, TableDetails, TableDetailsBuilder,
};
use crate::server::TextRows;

/// Databases of the server itself.
const SYSTEM_DATABASES: [&str; 3] = ["system", "information_schema", "INFORMATION_SCHEMA"];

/// Code of a reading the account has no right to (`ACCESS_DENIED`).
const ACCESS_DENIED: u32 = 497;

/// Query of the databases.
const DATABASES_QUERY: &str = "SELECT name, comment FROM system.databases ORDER BY name";

/// Objects of the server: their kind, their name.
const SERVER_OBJECTS: [(ObjectKind, &str); 2] = [
    (
        ObjectKind::Function,
        "SELECT name FROM system.functions WHERE origin != 'System' ORDER BY name",
    ),
    (
        ObjectKind::Role,
        "SELECT name FROM (SELECT name FROM system.roles UNION ALL SELECT name FROM system.users) \
         ORDER BY name",
    ),
];

/// Reader of the catalog of a server, through the requests of a session.
pub(super) struct ClickhouseCatalog<'a> {
    /// Requests of the session.
    link: &'a Link,
    /// Turn of the requests on the session.
    turn: &'a Mutex<()>,
}

impl<'a> ClickhouseCatalog<'a> {
    /// Reader through the requests `link`, each in its `turn`.
    pub(super) fn new(link: &'a Link, turn: &'a Mutex<()>) -> Self {
        Self { link, turn }
    }

    /// Rows of `sql`, traced.
    async fn rows(&self, sql: &str) -> Result<TextRows, ConnectorError> {
        let _turn = self.turn.lock().await;
        Ok(traced_rows(self.link, sql).await?)
    }

    /// Rows of `sql`, traced; none when the account may not read them.
    async fn allowed_rows(&self, sql: &str) -> Result<TextRows, ConnectorError> {
        let _turn = self.turn.lock().await;
        match traced_rows(self.link, sql).await {
            Err(error) if error.code() == Some(ACCESS_DENIED) => Ok(Vec::new()),
            rows => Ok(rows?),
        }
    }

    /// Objects of the server.
    async fn server_objects(&self) -> Result<Vec<ObjectInfo>, ConnectorError> {
        let mut objects = Vec::new();
        for (kind, sql) in SERVER_OBJECTS {
            for row in self.allowed_rows(sql).await? {
                let [name] = texts(row);
                objects.push(object(name, kind));
            }
        }
        Ok(objects)
    }

    /// Objects of the database `database`.
    async fn database_objects(&self, database: &str) -> Result<Vec<ObjectInfo>, ConnectorError> {
        let sql = format!(
            "SELECT name, engine, toString(uuid), toString(total_rows), comment \
             FROM system.tables WHERE database = {} ORDER BY name",
            literal(database)
        );
        let rows = self.rows(&sql).await?;
        let system = SYSTEM_DATABASES.contains(&database);
        let mut views = Vec::new();
        let mut objects: Vec<ObjectInfo> = rows
            .into_iter()
            .map(|row| {
                let [name, engine, uuid, total_rows, comment] = texts(row);
                let kind = if system {
                    ObjectKind::SystemTable
                } else {
                    kind_of(&engine)
                };
                if kind == ObjectKind::MaterializedView {
                    views.push((name.clone(), uuid));
                }
                ObjectInfo {
                    rows: total_rows.parse().ok(),
                    comment,
                    ..object(name, kind)
                }
            })
            .collect();
        for object in &mut objects {
            object.parent = view_of(&object.name, &views);
        }
        Ok(objects)
    }

    /// Details of the tables of the database `database`.
    async fn table_details(&self, database: &str) -> Result<Vec<TableDetails>, ConnectorError> {
        let database = literal(database);
        let mut builder = TableDetailsBuilder::default();
        let columns = format!(
            "SELECT table, name, type, default_kind, default_expression, compression_codec, comment, \
             if(is_in_primary_key, 'MUL', '') \
             FROM system.columns WHERE database = {database} ORDER BY table, position"
        );
        for row in self.rows(&columns).await? {
            let [
                table,
                name,
                column_type,
                kind,
                expression,
                codec,
                comment,
                key,
            ] = texts(row);
            let column = ColumnInfo {
                name,
                nullable: nullable(&column_type),
                column_type,
                comment,
                expression: expression_of(&kind, expression),
                codec: some(codec),
                // The sparse primary key may repeat: the role of an index
                // that is not unique.
                key,
                ..ColumnInfo::default()
            };
            builder.column(&table, column);
        }
        let tables = format!(
            "SELECT name, engine_full, partition_key, sorting_key, primary_key, create_table_query \
             FROM system.tables WHERE database = {database} ORDER BY name"
        );
        for row in self.rows(&tables).await? {
            let [
                name,
                definition,
                partition_key,
                sorting_key,
                primary_key,
                create,
            ] = texts(row);
            let created = Created::read(&create);
            let table = builder.table(&name);
            for (column, ttl) in created.ttls {
                if let Some(column) = table.columns.iter_mut().find(|known| known.name == column) {
                    column.ttl = Some(ttl);
                }
            }
            table.constraints = created.constraints;
            table.storage = some(engine(&definition).to_string());
            table.ttl = table_ttl(&definition).map(str::to_string);
            table.partition_key = some(partition_key);
            table.sorting_key = some(sorting_key);
            table.sparse_primary_key = some(primary_key);
        }
        let indexes = format!(
            "SELECT table, name, type_full, expr, toString(granularity) \
             FROM system.data_skipping_indices WHERE database = {database} ORDER BY table, name"
        );
        for row in self.allowed_rows(&indexes).await? {
            let [table, name, method, expressions, granularity] = texts(row);
            let index = IndexInfo {
                name,
                columns: split(&expressions).into_iter().map(index_part).collect(),
                method: some(method),
                granularity: granularity.parse().ok(),
                ..IndexInfo::default()
            };
            builder.index_part(&table, index);
        }
        let projections = format!(
            "SELECT table, name, query FROM system.projections \
             WHERE database = {database} ORDER BY table, name"
        );
        for row in self.allowed_rows(&projections).await? {
            let [table, name, definition] = texts(row);
            let projection = ProjectionInfo { name, definition };
            builder.table(&table).projections.push(projection);
        }
        Ok(builder.build())
    }
}

/// The `N` texts of a row, empty for NULL.
fn texts<const N: usize>(row: Vec<Option<String>>) -> [String; N] {
    let mut row = row.into_iter();
    std::array::from_fn(|_| row.next().flatten().unwrap_or_default())
}

/// `text`, `None` when it is empty.
fn some(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// Object `name` of kind `kind`, of which nothing else is known.
fn object(name: String, kind: ObjectKind) -> ObjectInfo {
    ObjectInfo {
        name,
        kind,
        subkind: None,
        parent: None,
        extension: None,
        rows: None,
        enabled: None,
        comment: String::new(),
    }
}

/// Kind of an object of a database, from its engine.
fn kind_of(engine: &str) -> ObjectKind {
    match engine {
        "View" | "LiveView" | "WindowView" => ObjectKind::View,
        "MaterializedView" => ObjectKind::MaterializedView,
        "Dictionary" => ObjectKind::Dictionary,
        _ => ObjectKind::Table,
    }
}

/// Materialized view whose rows the table `table` keeps, among `views` (name
/// and UUID): the server names it after the view, by its UUID, or by its
/// name in a database without UUIDs.
fn view_of(table: &str, views: &[(String, String)]) -> Option<String> {
    let by_uuid = table.strip_prefix(".inner_id.");
    let by_name = table.strip_prefix(".inner.");
    views
        .iter()
        .find(|(name, uuid)| by_uuid == Some(uuid) || by_name == Some(name))
        .map(|(name, _)| name.clone())
}

/// Expression of a column, from its kind (`default_kind`, empty for a column
/// without one).
fn expression_of(kind: &str, text: String) -> Option<ColumnExpression> {
    let kind = match kind {
        "DEFAULT" => ColumnExpressionKind::Default,
        "MATERIALIZED" => ColumnExpressionKind::Materialized,
        "ALIAS" => ColumnExpressionKind::Alias,
        // The server gives an expression to an `EPHEMERAL` written alone.
        "EPHEMERAL" => {
            let text = if text.starts_with("defaultValueOfTypeName(") {
                String::new()
            } else {
                text
            };
            return Some(ColumnExpression {
                kind: ColumnExpressionKind::Ephemeral,
                text,
            });
        }
        _ => return None,
    };
    Some(ColumnExpression { kind, text })
}

/// Part of an index: a column by its name, an expression in parentheses.
fn index_part(expression: &str) -> String {
    let is_name = expression
        .chars()
        .all(|character| character.is_alphanumeric() || character == '_');
    if is_name {
        expression.to_string()
    } else {
        format!("({expression})")
    }
}

impl CatalogReader for ClickhouseCatalog<'_> {
    fn namespaces(&mut self) -> BoxFuture<'_, Result<Vec<NamespaceInfo>, ConnectorError>> {
        Box::pin(async move {
            let rows = self.rows(DATABASES_QUERY).await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    let [name, comment] = texts(row);
                    NamespaceInfo {
                        system: SYSTEM_DATABASES.contains(&name.as_str()),
                        namespace: Namespace::single(name),
                        comment,
                    }
                })
                .collect())
        })
    }

    fn objects<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<ObjectInfo>, ConnectorError>> {
        Box::pin(async move {
            match namespace.innermost() {
                Some(database) => self.database_objects(database).await,
                None => self.server_objects().await,
            }
        })
    }

    fn details<'a>(
        &'a mut self,
        namespace: &'a Namespace,
    ) -> BoxFuture<'a, Result<Vec<TableDetails>, ConnectorError>> {
        Box::pin(async move { self.table_details(namespace.name()).await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_table_of_a_materialized_view_under_it() {
        let views = [("mv".to_string(), "56b2".to_string())];
        assert_eq!(view_of(".inner_id.56b2", &views).as_deref(), Some("mv"));
        assert_eq!(view_of(".inner.mv", &views).as_deref(), Some("mv"));
        assert_eq!(view_of(".inner_id.ffff", &views), None);
        assert_eq!(view_of("mv", &views), None);
    }

    #[test]
    fn writes_a_computed_part_of_an_index_in_parentheses() {
        assert_eq!(index_part("b"), "b");
        assert_eq!(index_part("lower(e)"), "(lower(e))");
    }

    #[test]
    fn leaves_out_the_expression_the_server_gives_to_an_ephemeral_column() {
        let text = |text: &str| expression_of("EPHEMERAL", text.to_string()).unwrap().text;
        assert_eq!(text("defaultValueOfTypeName('UInt8')"), "");
        assert_eq!(text("a + 1"), "a + 1");
        assert_eq!(expression_of("", String::new()), None);
    }
}
