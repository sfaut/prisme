//! Values of DuckDB as Prisme shows them, and the columns of a result
//! (`docs/roadmaps/DUCKDB.md`, decision 16).
//!
//! A result comes as the data chunks of DuckDB, read through its C
//! interface v2 (`duckdb-neo`): every value in its native type, `VARIANT`,
//! `UHUGEINT` and `TIMETZ` included. Each value becomes the text DuckDB
//! writes for it (`duckdb_v2_value_to_string`), the same as
//! `CAST (... AS VARCHAR)` for every type measured but `TIMESTAMPTZ`
//! (`docs/reference/SQL-COMPARISON.md`, section 7, "Through `duckdb-neo`"),
//! which it writes in UTC; a value that holds a `TIMESTAMPTZ` is cast to
//! `VARCHAR` by the connection instead, in the time zone of the session, unless
//! the session asks for UTC (`ZonedText`, `docs/roadmaps/DUCKDB.md`, decision
//! 41). A floating-point number is written in plain decimal (`number_text`), a
//! `BLOB` in hexadecimal (`columns::hex`), as every engine writes them. A
//! column is typed by its logical type, named as DuckDB names it
//! (`DECIMAL(38,9)`, `STRUCT(a INTEGER, b VARCHAR)`). DuckDB gives no origin
//! of a result column.

use duckdb_neo::connection::Connection;
use duckdb_neo::data_chunk::DataChunk;
use duckdb_neo::enums::LogicalTypeID;
use duckdb_neo::logical_type::LogicalType;
use duckdb_neo::schema::Schema;
use duckdb_neo::types::BlobValue;
use duckdb_neo::vector::Unknown;
use duckdb_neo::{Parameters, Result};

use crate::api::{ColumnMeta, ZonedText};
use crate::columns::{Cell, ColumnTypeInfo, TypeFamily, hex};
use crate::number_text;

/// Name DuckDB gives the alias of a `VARCHAR` that holds JSON.
const JSON: &str = "JSON";

/// Name DuckDB gives a timestamp with time zone in the name of a type.
const ZONED: &str = "TIMESTAMP WITH TIME ZONE";

/// A column of a result: its meta, and how its values are written.
#[derive(Debug, Clone)]
pub(super) struct Column {
    /// Name and type, as the session gives them.
    pub(super) meta: ColumnMeta,
    /// How its values are written.
    form: CellForm,
    /// Does it hold timestamps with time zone, written in the time zone of
    /// the session?
    in_session: bool,
}

impl Column {
    /// Is it written in the time zone of the session?
    pub(super) fn in_session(&self) -> bool {
        self.in_session
    }
}

/// How the values of a column are written, from its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellForm {
    /// The text DuckDB writes.
    Text,
    /// Floating-point number, in plain decimal (`number_text`).
    Float,
    /// `BLOB`, in hexadecimal: DuckDB writes `\xFF` for a byte that is
    /// not printable, and the others as they are.
    Bytes,
}

/// `VARCHAR`, the type a value is cast to in the time zone of the session.
///
/// # Errors
///
/// Fails if the library cannot create it.
pub(super) fn varchar(connection: &Connection) -> Result<LogicalType> {
    LogicalType::create_from_id(connection, LogicalTypeID::Varchar, Parameters::None)
}

/// Columns of a result, from its schema, its timestamps with time zone
/// written as `zoned_text` asks.
///
/// # Errors
///
/// Fails if the library cannot read the schema.
pub(super) fn columns(schema: &Schema, zoned_text: ZonedText) -> Result<Vec<Column>> {
    schema
        .iter()?
        .map(|column| {
            let (name, logical) = column?;
            let id = logical.id()?;
            let type_name = logical.to_text()?;
            let in_session = zoned_text == ZonedText::Session && type_name.contains(ZONED);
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
                form: match id {
                    LogicalTypeID::Float | LogicalTypeID::Double => CellForm::Float,
                    LogicalTypeID::Blob => CellForm::Bytes,
                    _ => CellForm::Text,
                },
                in_session,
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

/// Cells of the row `row` of `chunk`, whose columns are `columns`; a
/// column in the time zone of the session is cast to `varchar` by
/// `connection` (`in_session`).
///
/// # Errors
///
/// Fails if the library cannot read or cast a value.
pub(super) fn cells(
    chunk: &DataChunk<'_>,
    columns: &[Column],
    row: usize,
    session: Option<(&Connection, &LogicalType)>,
) -> Result<Vec<Cell>> {
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let value = chunk.get_vector_at::<Unknown>(index)?.get_value_slow(row)?;
            if value.is_null()? {
                return Ok(None);
            }
            if column.form == CellForm::Bytes {
                return Ok(value.get::<BlobValue>()?.map(|bytes| hex(&bytes.0)));
            }
            let text = match session {
                Some((connection, varchar)) if column.in_session => {
                    value.cast(connection, varchar)?.dbg_string()?
                }
                _ => value.dbg_string()?,
            };
            Ok(Some(if column.form == CellForm::Float {
                number_text::plain_decimal(&text).into_owned()
            } else {
                text
            }))
        })
        .collect()
}

/// Text of the cell `index` of a row read by `texts`, empty for NULL.
pub(super) fn text(row: &[Cell], index: usize) -> String {
    row.get(index).cloned().flatten().unwrap_or_default()
}

/// Is the cell `index` of a row read by `texts` true?
pub(super) fn flag(row: &[Cell], index: usize) -> bool {
    row.get(index).and_then(Option::as_deref) == Some("true")
}

/// Rows of `sql` run with `parameters` on `connection`, each value as its
/// text (`None` for NULL), traced: the small queries of the connector
/// (catalog, databases, state).
///
/// # Errors
///
/// Fails with the error of the engine.
pub(super) fn texts(
    connection: &Connection,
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
