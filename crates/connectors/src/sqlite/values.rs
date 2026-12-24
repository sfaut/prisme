//! Values of SQLite as Prisme shows them, and the columns of a result. A
//! value becomes the text Prisme shows: an integer in decimal, a real with
//! the fewest digits that read back the same value, in plain decimal
//! (`docs/roadmaps/SQLITE.md`, decision 14), a text as it is, a blob in
//! hexadecimal (`0x...`), as MySQL shows its binary data. A column is typed
//! by its declared type, else by the class of its first value.

use rusqlite::types::{Type, ValueRef};
use rusqlite::{Connection, Row, Statement};

use crate::api::ColumnMeta;
use crate::columns::{Cell, ColumnOrigin, ColumnTypeInfo, TypeFamily, hex, text_or_hex};
use crate::number_text;

/// Column of a statement, before its first row: its name, its declared type
/// and its origin.
pub(super) struct Described {
    /// Name of the column.
    name: String,
    /// Declared type of the column it reads, `None` for an expression.
    declared: Option<String>,
    /// Column of a table it reads, if any.
    origin: Option<ColumnOrigin>,
}

/// Columns of `statement`, with their origin: the schema, the table and the
/// column they read, and whether that column is in the primary key.
pub(super) fn describe(connection: &Connection, statement: &Statement<'_>) -> Vec<Described> {
    statement
        .columns()
        .zip(statement.columns_with_metadata())
        .map(|(column, metadata)| {
            let origin = match (
                metadata.database_name(),
                metadata.table_name(),
                metadata.origin_name(),
            ) {
                (Some(schema), Some(table), Some(name)) => Some(ColumnOrigin {
                    schema: schema.to_string(),
                    table: table.to_string(),
                    column: name.to_string(),
                    primary_key: connection
                        .column_metadata(Some(schema), table, name)
                        .is_ok_and(|(_, _, _, primary_key, _)| primary_key),
                }),
                _ => None,
            };
            Described {
                name: column.name().to_string(),
                declared: column
                    .decl_type()
                    .filter(|declared| !declared.is_empty())
                    .map(str::to_string),
                origin,
            }
        })
        .collect()
}

/// Columns of a result, typed by their declared type, else by the storage
/// class of their value in the first row `classes`.
pub(super) fn columns(described: Vec<Described>, classes: Option<&[Type]>) -> Vec<ColumnMeta> {
    described
        .into_iter()
        .enumerate()
        .map(|(index, column)| {
            let class = classes.and_then(|classes| classes.get(index)).copied();
            let (family, name) = match &column.declared {
                Some(declared) => (declared_family(declared), declared.clone()),
                None => class_family(class),
            };
            ColumnMeta {
                name: column.name,
                right_aligned: family.is_right_aligned(),
                type_info: ColumnTypeInfo {
                    family,
                    name,
                    origin: column.origin,
                },
            }
        })
        .collect()
}

/// Family of a declared type: that of its name when it names a type of
/// another engine (`BOOLEAN`, `UUID`, `JSON`, `JSONB`, `ENUM`, `INTERVAL`,
/// `DATE`, `DATETIME`, `TIMESTAMP`, `TIME`, `BIT`, the geometries), as the
/// user declared it (`docs/reference/TYPE-FAMILIES.md`); else by the
/// rules of the affinity of SQLite (section 3.1 of its documentation of the
/// types): `INT` gives an integer; `CHAR`, `CLOB` or `TEXT` a text; `BLOB`
/// binary data; `REAL`, `FLOA` or `DOUB` a floating-point number; anything
/// else a decimal.
///
/// A value keeps its storage class whatever the family: the text of a cell
/// comes from its class, and the CTE of a result writes the bits and the
/// geometries of SQLite by that class (`FlavorSpec.valuesTyped`, in
/// `web/src/api/flavors.ts`), never turning an integer into bits.
fn declared_family(declared: &str) -> TypeFamily {
    let upper = declared.to_ascii_uppercase();
    let word = upper.split(['(', ' ']).next().unwrap_or("");
    let named = match word {
        "BOOLEAN" | "BOOL" => Some(TypeFamily::Boolean),
        "UUID" | "GUID" => Some(TypeFamily::Uuid),
        "JSON" | "JSONB" => Some(TypeFamily::Json),
        "ENUM" => Some(TypeFamily::Enum),
        "INTERVAL" => Some(TypeFamily::Interval),
        "DATE" => Some(TypeFamily::Date),
        "DATETIME" | "TIMESTAMP" => Some(TypeFamily::Datetime),
        "TIME" => Some(TypeFamily::Time),
        "BIT" => Some(TypeFamily::Bit),
        "GEOMETRY" | "POINT" | "LINESTRING" | "POLYGON" | "MULTIPOINT" | "MULTILINESTRING"
        | "MULTIPOLYGON" | "GEOMETRYCOLLECTION" => Some(TypeFamily::Geometry),
        _ => None,
    };
    if let Some(family) = named {
        return family;
    }
    let has = |part: &str| upper.contains(part);
    if has("INT") {
        TypeFamily::Integer
    } else if has("CHAR") || has("CLOB") || has("TEXT") {
        TypeFamily::Text
    } else if has("BLOB") {
        TypeFamily::Binary
    } else if has("REAL") || has("FLOA") || has("DOUB") {
        TypeFamily::Float
    } else {
        TypeFamily::Decimal
    }
}

/// Family and name of a column without a declared type, from the storage
/// class of its first value; `Other` without a value.
fn class_family(class: Option<Type>) -> (TypeFamily, String) {
    let (family, name) = match class {
        Some(Type::Integer) => (TypeFamily::Integer, "INTEGER"),
        Some(Type::Real) => (TypeFamily::Float, "REAL"),
        Some(Type::Text) => (TypeFamily::Text, "TEXT"),
        Some(Type::Blob) => (TypeFamily::Binary, "BLOB"),
        Some(Type::Null) | None => (TypeFamily::Other, ""),
    };
    (family, name.to_string())
}

/// Storage classes of the values of a row.
pub(super) fn classes(row: &Row<'_>) -> Vec<Type> {
    (0..row.as_ref().column_count())
        .map(|index| {
            row.get_ref(index)
                .map_or(Type::Null, |value| value.data_type())
        })
        .collect()
}

/// Cells of a row, as Prisme shows them.
pub(super) fn cells(row: &Row<'_>) -> Vec<Cell> {
    (0..row.as_ref().column_count())
        .map(|index| row.get_ref(index).ok().and_then(cell))
        .collect()
}

/// Text of a value, `None` for NULL.
fn cell(value: ValueRef<'_>) -> Cell {
    match value {
        ValueRef::Null => None,
        ValueRef::Integer(number) => Some(number.to_string()),
        ValueRef::Real(number) => Some(number_text::float(number)),
        ValueRef::Text(bytes) => Some(text_or_hex(bytes.to_vec())),
        ValueRef::Blob(bytes) => Some(hex(bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_a_declared_type_the_family_of_its_name_else_of_its_affinity() {
        for (declared, family) in [
            ("BOOLEAN", TypeFamily::Boolean),
            ("uuid", TypeFamily::Uuid),
            ("JSONB", TypeFamily::Json),
            ("ENUM", TypeFamily::Enum),
            // `INT` in its name gave it the affinity of the integers.
            ("INTERVAL", TypeFamily::Interval),
            ("DATETIME", TypeFamily::Datetime),
            ("TIMESTAMP(6)", TypeFamily::Datetime),
            ("UNSIGNED BIG INT", TypeFamily::Integer),
            ("VARCHAR(255)", TypeFamily::Text),
            ("BLOB", TypeFamily::Binary),
            ("DOUBLE PRECISION", TypeFamily::Float),
            ("NUMERIC(10, 2)", TypeFamily::Decimal),
            ("BIT(8)", TypeFamily::Bit),
            // `INT` in its name gave it the affinity of the integers.
            ("POINT", TypeFamily::Geometry),
            ("MultiPolygon", TypeFamily::Geometry),
            ("ANY", TypeFamily::Decimal),
        ] {
            assert_eq!(declared_family(declared), family, "{declared}");
        }
    }
}
