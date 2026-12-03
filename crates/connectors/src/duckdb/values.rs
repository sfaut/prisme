//! Values of DuckDB as Prisme shows them, and the columns of a result
//! (`docs/TODO-DUCKDB.md`, decision 16).
//!
//! A result comes as the data chunks of DuckDB, read through its C
//! interface v2 (`duckdb-neo`): every value in its native type, `VARIANT`,
//! `UHUGEINT` and `TIMETZ` included. Each value becomes the text DuckDB
//! writes for it (`duckdb_v2_value_to_string`), the same as
//! `CAST (... AS VARCHAR)` for every type measured but `TIMESTAMPTZ`
//! (`docs/SQL-COMPARISON.md`, section 7, "Through `duckdb-neo`"); a
//! floating-point number is written in plain decimal (`number_text`). A
//! column is typed by its logical type, named as DuckDB names it
//! (`DECIMAL(38,9)`, `STRUCT(a INTEGER, b VARCHAR)`). DuckDB gives no origin
//! of a result column.

use duckdb_neo::Result;
use duckdb_neo::data_chunk::DataChunk;
use duckdb_neo::enums::LogicalTypeID;
use duckdb_neo::schema::Schema;
use duckdb_neo::vector::Unknown;

use crate::api::ColumnMeta;
use crate::columns::{Cell, ColumnTypeInfo, TypeFamily};
use crate::number_text;

/// Name DuckDB gives the alias of a `VARCHAR` that holds JSON.
const JSON: &str = "JSON";

/// A column of a result: its meta, and whether its values are written in
/// plain decimal.
#[derive(Debug, Clone)]
pub(super) struct Column {
    /// Name and type, as the session gives them.
    pub(super) meta: ColumnMeta,
    /// Is it a floating-point number, written in plain decimal?
    floating: bool,
}

/// Columns of a result, from its schema.
///
/// # Errors
///
/// Fails if the library cannot read the schema.
pub(super) fn columns(schema: &Schema) -> Result<Vec<Column>> {
    schema
        .iter()?
        .map(|column| {
            let (name, logical) = column?;
            let id = logical.id()?;
            let type_name = logical.to_text()?;
            let family = if type_name == JSON {
                TypeFamily::Json
            } else {
                family(id)
            };
            Ok(Column {
                meta: ColumnMeta {
                    name: name.to_string(),
                    type_info: ColumnTypeInfo {
                        family,
                        name: type_name,
                        origin: None,
                    },
                    right_aligned: family.is_right_aligned(),
                },
                floating: matches!(id, LogicalTypeID::Float | LogicalTypeID::Double),
            })
        })
        .collect()
}

/// Family of a logical type of DuckDB.
fn family(id: LogicalTypeID) -> TypeFamily {
    use LogicalTypeID::*;
    match id {
        Boolean => TypeFamily::Boolean,
        TinyInt | SmallInt | Integer | BigInt | UTinyInt | USmallInt | UInteger | UBigInt
        | HugeInt | UHugeInt | BigNum => TypeFamily::Integer,
        Decimal => TypeFamily::Decimal,
        Float | Double => TypeFamily::Float,
        Varchar => TypeFamily::Text,
        Blob => TypeFamily::Binary,
        Bit => TypeFamily::Bit,
        Date => TypeFamily::Date,
        Time | TimeNs | TimeTz => TypeFamily::Time,
        Timestamp | TimestampSec | TimestampMs | TimestampNs | TimestampTz | TimestampTzNs => {
            TypeFamily::Datetime
        }
        Interval => TypeFamily::Interval,
        Uuid => TypeFamily::Uuid,
        Enum => TypeFamily::Enum,
        List | Array => TypeFamily::List,
        Struct | Tuple => TypeFamily::Struct,
        Map => TypeFamily::Map,
        Union => TypeFamily::Union,
        Variant => TypeFamily::Variant,
        Geometry => TypeFamily::Geometry,
        _ => TypeFamily::Other,
    }
}

/// Cells of the row `row` of `chunk`, whose columns are `columns`.
///
/// # Errors
///
/// Fails if the library cannot read a value.
pub(super) fn cells(chunk: &DataChunk<'_>, columns: &[Column], row: usize) -> Result<Vec<Cell>> {
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let value = chunk.get_vector_at::<Unknown>(index)?.get_value_slow(row)?;
            if value.is_null()? {
                return Ok(None);
            }
            let text = value.dbg_string()?;
            Ok(Some(if column.floating {
                number_text::plain_decimal(&text).into_owned()
            } else {
                text
            }))
        })
        .collect()
}

/// Rows of `sql` run with `parameters` on `connection`, each value as its
/// text (`None` for NULL), traced: the small queries of the connector
/// (catalog, databases, state).
///
/// # Errors
///
/// Fails with the error of the engine.
pub(super) fn texts(
    connection: &duckdb_neo::connection::Connection,
    sql: &str,
    parameters: &[&str],
) -> Result<Vec<Vec<Cell>>> {
    let trace = crate::sql_log::bound(sql, parameters);
    crate::sql_log::traced_blocking(&trace, || {
        let owned: Vec<String> = parameters.iter().map(|text| text.to_string()).collect();
        let bound: Vec<&dyn duckdb_neo::QueryParameter> = owned
            .iter()
            .map(|text| text as &dyn duckdb_neo::QueryParameter)
            .collect();
        let parameters = if bound.is_empty() {
            duckdb_neo::Parameters::None
        } else {
            duckdb_neo::Parameters::Positional(&bound)
        };
        let mut result = connection.query(sql, parameters)?;
        let mut rows = Vec::new();
        while let Some(chunk) = result.next_chunk()? {
            for row in 0..chunk.row_count()? {
                let mut cells = Vec::with_capacity(chunk.col_count());
                for column in 0..chunk.col_count() {
                    let value = chunk
                        .get_vector_at::<Unknown>(column)?
                        .get_value_slow(row)?;
                    cells.push(if value.is_null()? {
                        None
                    } else {
                        Some(value.dbg_string()?)
                    });
                }
                rows.push(cells);
            }
        }
        Ok(rows)
    })
}
